"""Forest: a clearing woven from roots around old carved stones, below a tree as large as a hill."""
from kit import *

SEED, WATER, LAMPS = 59, -0.14, []
LOOK = dict(dark=(0.86, 1.0, 1.0), light=(1.08, 1.04, 0.82), gain=0.70, rich=1.08, air=7500, haze=(0.58, 0.62, 0.40), sky=1.25, world=1.05, front=0.35, slab=("Rock059", (0.40, 0.42, 0.34)))
BED = 0.88  # where the brook runs on the right, of the way to the side


def ground(fine):
    X, Y = ground_grid(fine)
    shape = X.shape
    q = np.random.default_rng(3)
    worn = fbm(shape, 0.5 / fine, 6, 0.55)
    # Old round stones set in a spiral, each its own shape, with earth and moss between them.
    pts, sizes = [], []
    for k in range(9):
        r0 = 4.25 + k * 1.02
        n = int(2 * np.pi * r0 / 1.42)
        for i in range(n):
            a = (i + 0.5 * (k % 2) + q.normal(0, 0.09)) * 2 * np.pi / n
            pts.append((r0 * math.cos(a) + q.normal(0, 0.06), r0 * math.sin(a) - 0.35 + q.normal(0, 0.06)))
    pts = np.array(pts)
    gap, which, off = cells(X + 0.06 * fbm(shape, 0.8 / fine, 4), Y + 0.06 * fbm(shape, 0.8 / fine, 4), pts)
    noise = rng.normal(0, 1, (4, len(pts))).astype(np.float32)
    out = edge(pts[:, 0], pts[:, 1], 0.78, 3.6)
    sunk = 0.02 * np.abs(noise[0]) + 0.17 * step(-0.05, 0.06, out + 0.025 * noise[1])
    dome = np.clip((gap - 0.045) / 0.13, 0, 1)
    stone = -sunk[which] + 0.095 * np.sqrt(np.clip(1 - (1 - dome) ** 2, 0, 1)) - 0.095 + 0.014 * worn + 0.022 * (noise[2][which] * off[..., 0] + noise[3][which] * off[..., 1])
    far = edge(X, Y, 0.80, 3.8) + 0.03 * fbm(shape, 1.6 / fine, 5)
    earth = -0.075 + 0.030 * worn + 0.05 * fbm(shape, 1.7 / fine, 4) * step(-0.1, 0.1, far) + 0.22 * step(0.02, 0.22, far)
    # The brook cuts in on the right.
    bank = X - (BED * (10.3 + 0.41 * Y) + 0.34 * np.sin(Y * 0.9 + 0.6) + 0.12 * fbm(shape, 1.2 / fine, 4))
    cut = step(0.72, 0.36, np.abs(bank))
    earth = earth * (1 - cut) + (-0.52 + 0.06 * worn + 0.10 * np.abs(bank)) * cut

    def knot(lines, circle):
        # Three leaves woven into each other, and a tree ring.
        circle(2.45, 0.045), circle(0.42, 0.055), circle(0.25, 0.03)
        t = np.linspace(0, 2 * np.pi, 400)
        for turn, w in ((0.0, 0.055), (math.pi / 3, 0.035)):
            lines(np.stack([(1.28 + 0.85 * np.cos(3 * (t - turn))) * np.cos(t), (1.28 + 0.85 * np.cos(3 * (t - turn))) * np.sin(t)], -1), w)
        for i in range(12):
            a = i * math.pi / 6 + 0.26
            c = np.array([math.cos(a), math.sin(a)])
            s = np.array([-c[1], c[0]])
            u = np.linspace(-1, 1, 20)[:, None]
            for e in (-1, 1):
                lines(c * (2.12 + 0.20 * u) + s * e * 0.075 * (1 - u**2), 0.025)

    carve = carving(X, Y, (0, -0.35), 3.5, 34, knot)
    d = np.hypot(X, Y + 0.35)
    disc = step(3.76, 3.69, d + 0.035 * worn)
    crack = cells(X + 0.22 * worn, Y + 0.22 * fbm(shape, 0.8 / fine, 5), q.uniform(-4, 4, (9, 2)))[0]
    flat = 0.0 + 0.010 * worn - 0.040 * carve - 0.05 * np.exp(-((crack / 0.014) ** 2))
    Z = np.maximum(stone, earth)
    bare = step(-0.004, 0.014, stone - earth)
    Z = Z * (1 - disc) + flat * disc
    bare = np.maximum(bare, disc)
    moss = np.clip(step(-0.15, 0.55, fbm(shape, 0.9 / fine, 6) + 0.9 * step(-0.20, 0.03, far) + 0.55 * step(0.13, 0.05, gap) * (1 - disc) - 1.05 * disc - 0.10), 0, 1)
    litter = np.clip((1 - bare) * step(-0.2, 0.3, fbm(shape, 1.3 / fine, 5)) * step(0.10, 0.0, cut), 0, 1)
    deep = np.clip(WATER - Z, 0, None) * step(0.9, 0.6, np.abs(bank))
    deep = np.clip(deep - 0.01, 0, None)
    keep = Y < 4.75 + 0.3 * worn
    zero = np.zeros(shape, np.float32)
    slope = np.gradient(0.34 * np.sin(Y[:, 0] * 0.9 + 0.6), fine)[:, None] * np.ones(shape, np.float32)
    tone = np.where(disc > 0.5, 0.92, 0.95 + 0.14 * noise[1][which])
    return dict(X=X, Y=Y, Z=Z, keep=keep, tone=tone, soil=(1 - bare).astype(np.float32), moss=moss * (1 - cut), litter=litter,
                flow=np.clip(deep * 1.3, 0, 1), way=(-0.6 * slope, -0.6 * np.ones_like(zero)), runes=carve * disc,
                wet=np.clip(0.22 + 0.5 * step(0.06, -0.06, Z) + 0.2 * worn, 0, 1) * (1 - 0.7 * moss), far=far, bank=bank, disc=disc)


def fern(P, at, size, key, fronds=11):
    """Adds the fronds of a fern to lists of blades."""
    q = np.random.default_rng(key)
    for i in range(fronds):
        a = i * 6.283 / fronds + q.uniform(-0.25, 0.25)
        long = size * q.uniform(0.75, 1.1)
        t = np.linspace(0, 1, 26)
        path = np.stack([np.cos(a) * long * t, np.sin(a) * long * t, long * (0.95 * t - 0.85 * t**2.1)], -1) + at
        way = np.gradient(path, axis=0)
        way /= np.linalg.norm(way, axis=1, keepdims=True)
        side = np.array([-math.sin(a), math.cos(a), 0.0])
        tone = q.uniform(0.75, 1.25)
        for s in (-1, 1):
            leaf = long * 0.34 * np.sin(np.pi * np.clip(t * 0.93 + 0.07, 0, 1)) ** 0.8 * (1 - 0.35 * t)
            d = (side * s * 0.95 + way * 0.45 + [0, 0, -0.10]) * leaf[:, None]
            P["at"].append(path), P["d"].append(d), P["w"].append(np.full(26, long * 0.058)), P["c"].append(np.full((26, 1), tone) * (0.6 + 0.6 * t[:, None]))


def stage(fine=0.0125):
    seed(SEED)
    reset()
    g = ground(fine)
    q = np.random.default_rng(21)
    floor = material("floor", [("Rock030", 3.0, (0.84, 0.86, 0.74), 0.80, None), ("Rock059", 3.0, (0.86, 0.80, 0.70), 0.80, "disc"), ("Ground048", 1.7, (1.0, 0.92, 0.72), 0.85, "soil"), ("ScatteredLeaves009", 1.9, (0.85, 0.72, 0.52), 0.8, "litter"), ("Moss002", 1.3, (1.15, 0.92, 0.55), 0.62, "moss")], 0.04, 1.0, extra=tinted)
    land("floor", g["X"], g["Y"], g["Z"], floor, "ground", {"tone": gray(g["tone"]), "soil": g["soil"], "litter": g["litter"], "moss": g["moss"], "disc": g["disc"]}, g["keep"])
    root = material("root", [("Bark016", 1.5, (0.80, 0.72, 0.62), 0.95, None), ("Moss002", 1.0, (0.95, 0.98, 0.50), 0.9, "up")], 0.07)
    stone = material("stone", [("Rock030", 2.0, (0.85, 0.86, 0.80), 1.05, None), ("Moss002", 1.0, (1.1, 0.92, 0.50), 0.7, "up")], 0.06)
    pale = plain("stem", (0.70, 0.62, 0.48), 0.6)
    red = plain("cap", (0.50, 0.075, 0.03), 0.35)
    glowing = plain("glowing", (0.25, 1.0, 0.62), 0.5, 0, 1.0)
    rune = plain("rune", (0.30, 1.0, 0.45), 1, 0, 2.4)
    green = grassy("fern", 0.8, 0.5)
    leaf_a, leaf_b, leaf_c = leafy("a", "LeafSet024", (0.85, 1.0, 0.55), 1.25), leafy("b", "LeafSet016", (0.90, 1.0, 0.6), 0.95), leafy("c", "LeafSet025", (0.8, 1.0, 0.6), 1.0)
    A, B, C = atlas("LeafSet024"), atlas("LeafSet016"), atlas("LeafSet025")
    fallen = leafy("fallen", "LeafSet030", (1.0, 0.9, 0.8), 0.95, 0.15, 0.0)
    F = atlas("LeafSet030")

    # Great roots come in from the sides and weave a low wall around the clearing.
    def creep(x, y, dx, dy, long, r, key, up=0.30):
        w = np.random.default_rng(key)
        p, d, path = np.array([x, y, 0.0]), np.array([dx, dy, 0.0]) / math.hypot(dx, dy), []
        for s in range(30):
            path.append(p.copy())
            d = d + np.r_[w.normal(0, 0.13, 2), 0]
            d /= np.linalg.norm(d)
            p = p + d * long / 30
            p[1] = min(p[1], 4.2)
            p[2] = r * 0.35 + up * abs(math.sin(s * 0.33 + key)) * (1 - s / 40)
        path = curve(path, 90)
        tube(path, r * np.linspace(1, 0.14, 90) ** 0.9, root, sides=30, bumps=0.22, size=0.35, key=key, ribs=0.07)
        for k in range(3):
            i = int(w.uniform(15, 70))
            if r > 0.12:
                a = math.atan2(*(path[i + 3] - path[i])[[1, 0]]) + w.choice([-1, 1]) * 0.7
                creep(path[i][0], path[i][1], math.cos(a), math.sin(a), long * 0.42, r * 0.42, key * 5 + k, up * 0.5)

    for i, (x, y, dx, dy, long, r) in enumerate([(-13.2, 3.2, 1, 0.10, 6.6, 0.46), (-13.0, 0.2, 1, 0.30, 5.0, 0.40), (-12.4, -3.0, 1, -0.10, 4.9, 0.40), (-11.0, -6.2, 1, 0.45, 4.4, 0.34), (13.4, 3.6, -1, 0.06, 6.4, 0.42), (13.2, 0.4, -1, 0.14, 3.6, 0.36), (12.6, -3.4, -1, -0.12, 3.8, 0.36), (-11.0, 3.9, 1, -0.02, 6.4, 0.30), (11.4, 3.9, -1, -0.02, 6.0, 0.30), (10.6, -6.4, -1, 0.35, 3.8, 0.30)]):
        creep(x, y, dx, dy, long * (0.30 if y > 3.8 else 0.60), r, 11 + i, 0.16)
    # The feet of two trees stand in the back corners.
    for x, y, r, key in ((-12.9, 4.3, 0.8, 1), (13.3, 4.6, 0.8, 2)):
        for k in range(9):
            a = k * 0.70 + key
            p = curve([(x + r * 0.55 * math.cos(a), y + r * 0.55 * math.sin(a), 2.6), (x + r * 0.8 * math.cos(a), y + r * 0.8 * math.sin(a), 0.9), (x + r * 2.1 * math.cos(a + 0.15), y + r * 1.9 * math.sin(a + 0.15), 0.0)], 40)
            tube(p, r * np.linspace(0.42, 0.10, 40), root, sides=24, bumps=0.2, size=0.4, key=k + key * 20, ribs=0.08)
        tube(curve([(x, y, -0.2), (x + 0.1, y, 1.5), (x + 0.2 * (1 if x > 0 else -1), y + 0.2, 4.5)], 60), r * np.linspace(1.0, 0.72, 60), root, sides=60, bumps=0.16, size=0.6, key=key, ribs=0.10)

    # Standing stones with letters that glow.
    for i, (x, y, w_, t_, lean, yaw) in enumerate([(-10.9, 3.5, 0.75, 1.25, (0.06, 0.08), 0.15), (-10.4, 1.0, 0.75, 1.35, (0.0, -0.10), 0.5), (11.4, 3.9, 0.75, 1.15, (0.05, -0.09), -0.15), (11.2, 1.8, 0.7, 1.05, (0.10, 0.18), -0.4), (-10.2, -1.7, 0.62, 0.95, (0.05, -0.16), 0.8), (10.9, -1.4, 0.7, 1.0, (0.0, 0.14), -0.8)]):
        ob = block((0, 0, t_ * 0.42), (w_, 0.42, t_), stone, chips=0.055, key=i, detail=40)
        from mathutils import Matrix, Euler
        M = Matrix.Translation((x, y, -0.05)) @ Euler((lean[0], lean[1], yaw)).to_matrix().to_4x4()
        ob.matrix_world = M
        w = np.random.default_rng(i + 5)
        P, S, T = [], [], []
        for k in range(3 if t_ > 1.3 else 2):
            z = t_ * (0.72 - 0.24 * k)
            P += [[0, -0.222, z]]
            S += [[0.022, 0.012, 0.19]]
            for _ in range(2):
                s = w.choice([-1, 1])
                P += [[0.05 * s, -0.222, z + w.choice([-0.05, 0.02, 0.07])]]
                S += [[0.10, 0.012, 0.022]]
        boxes(P, S, np.zeros(len(P)), rune, "near", "fire").matrix_world = M
        lamp(M @ __import__("mathutils").Vector((0, -0.5, t_ * 0.6)), 5, (0.3, 1.0, 0.45), 0.2)

    # Ferns, bushes, grass and mushrooms along the edges.
    P = {k: [] for k in ("at", "d", "w", "c")}
    spots = []
    n = 0
    while n < 74:
        side = q.choice([-1, 1])
        y = q.uniform(-6.2, 5.0)
        u = q.uniform(0.91, 1.16)
        x = side * (10.3 + 0.41 * y) * u
        if side > 0 and abs(u - BED) < 0.055:
            continue
        fern(P, np.array([x, y, 0.0]), q.uniform(0.45, 0.95) * (0.8 + 0.6 * (u - 0.86) / 0.28), n, q.integers(8, 13))
        spots.append((x, y))
        n += 1
    for i in range(14):
        fern(P, np.array([q.uniform(-8.5, 8.5), q.uniform(4.45, 4.9), 0.0]), q.uniform(0.12, 0.24), 200 + i)
    at, d, w_, c_ = (np.concatenate(P[k]) for k in ("at", "d", "w", "c"))
    blades(at, d[:, 2], d[:, :2], w_, green, "near", c_ * np.array([[0.13, 0.26, 0.045]]), 4)
    M_, S_ = [], []
    for i in range(34):
        side = q.choice([-1, 1])
        y = q.uniform(-6.0, 5.2)
        x = side * (10.3 + 0.41 * y) * q.uniform(1.0, 1.2)
        M_.append((x, y, q.uniform(0.15, 0.55))), S_.append((q.uniform(0.35, 0.7),) * 2 + (q.uniform(0.3, 0.6),))
    foliage(M_[:14], S_[:14], 0.24, 420, leaf_a, A, "near", 1, tint=(1.1, 1.0, 0.7))
    foliage(M_[14:24], S_[14:24], 0.26, 380, leaf_b, B, "near", 2)
    foliage(M_[24:], S_[24:], 0.24, 380, leaf_c, C, "near", 3)
    # Leaves of the great trees hang in from above.
    foliage([(-12.2, 3.6, 2.7), (-10.9, 4.6, 3.1), (12.6, 3.9, 2.8), (11.4, 5.0, 3.1)], [(1.3, 1.0, 0.6)] * 4, 0.28, 700, leaf_b, B, "near", 5)
    n = 90000
    x, y = q.uniform(-13, 13, n), q.uniform(-6.5, 4.8, n)
    pick = lambda k: g[k][np.clip(((y + 7.0) / fine).astype(int), 0, g["Z"].shape[0] - 1), np.clip(((x + 13.2) / fine).astype(int), 0, g["Z"].shape[1] - 1)]
    ok = (pick("soil") * pick("moss") > 0.45) & (pick("flow") < 0.01) & (pick("far") > -0.12 + q.uniform(0, 0.12, n))
    x, y = x[ok], y[ok]
    t = q.uniform(0.06, 0.20, len(x))
    blades(np.stack([x, y, pick("Z") - 0.01], -1), t, q.normal(0, 0.45, (len(x), 2)) * t[:, None], np.full(len(x), 0.013), green, "near", q.uniform(0.6, 1.2, (len(x), 1)) * np.array([[0.15, 0.24, 0.045]]), 4)
    n = 520
    x, y = q.uniform(-11.5, 11.5, n), q.uniform(-6, 4.4, n)
    u = np.abs(x) / (10.3 + 0.41 * y)
    ok = (q.random(n) < 0.10 + 0.9 * step(0.55, 0.85, u)) & (pick("flow") < 0.01)
    x, y = x[ok], y[ok]
    a = q.uniform(0, 6.28, len(x))
    s = q.uniform(0.11, 0.20, len(x))
    cell = F[q.integers(0, len(F), len(x))]
    along = np.stack([np.cos(a) * s * 0.5, np.sin(a) * s * 0.5, q.uniform(0.0, 0.03, len(x))], -1)
    side = np.stack([-np.sin(a) * s, np.cos(a) * s, q.uniform(-0.02, 0.02, len(x))], -1)
    cards(np.stack([x, y, pick("Z") + 0.02], -1), side, along, cell, fallen, "ground", q.uniform(0.7, 1.2, (len(x), 1)) * np.ones((1, 3)), 0.1)
    for i, (x_, y_, m, big) in enumerate([(-10.0, 4.0, glowing, 1.0), (10.2, 4.2, glowing, 0.9), (-9.3, -0.1, red, 1.0), (-9.2, -3.7, glowing, 0.9), (9.95, 1.9, red, 0.9), (8.5, -4.9, glowing, 1.0), (-8.4, -5.3, red, 0.9), (-5.1, 4.5, red, 0.7), (4.9, 4.55, glowing, 0.7)]):
        for k in range(7):
            px, py, s = x_ + q.normal(0, 0.22), y_ + q.normal(0, 0.17), q.uniform(0.07, 0.17) * big
            tube([(px, py, -0.12), (px + 0.02, py, s * 1.2), (px + 0.03, py, s * 2.2)], s * 0.20, pale, sides=10, bumps=0.1)
            b = np.linspace(0, np.pi / 2, 10)
            lathe([(s * 0.3, s * 2.0), (s * 0.95, s * 1.95)] + [(s * math.cos(v), s * 2.0 + s * 0.75 * math.sin(v)) for v in b], m, (px + 0.03, py, 0), 24, light="fire" if m is glowing else None)
        if m is glowing:
            lamp((x_, y_, 0.45), 9, (0.25, 1.0, 0.6), 0.15)
    for i in range(60):
        y = q.uniform(-6, 4.7)
        x = BED * (10.3 + 0.41 * y) + 0.34 * math.sin(y * 0.9 + 0.6) + q.choice([-1, 1]) * q.uniform(0.3, 0.75)
        s = q.uniform(0.06, 0.24)
        rock((x, y, -0.22), (s, s, s * 0.7), stone, i, "ground", 4)

    foliage([(-6.6, -6.7, 3.2), (-5.2, -7.2, 2.8), (6.6, -6.8, 3.2), (7.4, -5.8, 3.0), (-7.6, -5.4, 3.2)], [(0.9, 0.6, 0.6)] * 5, 0.42, 60, leaf_b, B, "front", 9)
    sky("DaySkyHDRI062B", 200, 0.75, (0.86, 1.0, 0.80), level=False, small=True)
    sun((-0.58, 0.40, 0.90), 4.6, (1.0, 0.92, 0.66), 1.5)
    return g


def world(fine=1.0):
    seed(17)
    reset(False)
    q = np.random.default_rng(9)
    from mathutils import Matrix, Euler
    bark = material("bark", [("Bark016", 30, (0.62, 0.50, 0.40), 0.55, None), ("Moss002", 26, (0.9, 0.95, 0.5), 0.7, "up")], 1.8)
    trunk_ = material("trunk", [("Bark016", 9, (0.55, 0.48, 0.42), 0.7, None)], 0.4)
    wall = material("wall", [("Bricks076A", 16, (0.86, 0.84, 0.72), 1.1, None), ("Moss002", 14, (0.9, 0.95, 0.5), 0.9, "up")], 0.4)
    slate = material("slate", [("Rock063", 18, (0.55, 0.60, 0.45), 0.9, None)], 0.4)
    floor = material("floor", [("Moss002", 24, (0.9, 1.0, 0.5), 0.8, None), ("Ground037", 40, (0.8, 0.9, 0.5), 0.9, "up")], 1.0)
    cliff = material("cliff", [("Rock063", 34, (0.8, 0.82, 0.7), 1.0, None), ("Moss002", 26, (0.9, 0.98, 0.5), 0.9, "up")], 1.6)
    glass = plain("window", (0.70, 1.0, 0.40), 1, 0, 6)
    white = plain("falls", (0.85, 0.97, 0.92), 1, 0, 0.8)
    crowns = [leafy("crown", "LeafSet024", (0.80, 1.0, 0.50), 1.15, 0.45), leafy("crown2", "LeafSet016", (0.95, 1.0, 0.55), 0.9, 0.45), leafy("crown3", "LeafSet024", (0.55, 0.85, 0.50), 0.9, 0.35)]
    places = [atlas("LeafSet024"), atlas("LeafSet016"), atlas("LeafSet024")]
    level = -24.0
    c = 4.0
    X, Y = np.meshgrid(np.arange(-2900, 2900, c, np.float32), np.arange(60, 1900, c, np.float32))
    Z = level + 9 * fbm(X.shape, 240 / c, 6) + 60 * step(700, 1800, Y) * (0.5 + 0.5 * fbm(X.shape, 700 / c, 4))
    land("floor", X, Y, Z, floor, "far")

    # The tree.
    far = 1020.0
    cx = across(0.14, far)
    for k in range(13):
        a = k * 0.4833 + 0.1
        p = curve([(cx + 24 * math.cos(a), far + 24 * math.sin(a), level + 58), (cx + 46 * math.cos(a), far + 34 * math.sin(a), level + 20), (cx + (104 + 20 * (k % 3)) * math.cos(a + 0.12), far + 66 * math.sin(a), level - 4)], 46)
        tube(p, np.linspace(17, 3.4, 46), bark, "far", 24, 0.26, 9, k, ribs=0.12)
    trunk = curve([(cx, far, level - 4), (cx + 6, far, level + 40), (cx - 5, far, level + 82), (cx + 4, far, level + 118)], 70)
    tube(trunk, np.interp(np.linspace(0, 1, 70), [0, 0.35, 1], [46, 31, 29]), bark, "far", 90, 0.20, 20, 2, ribs=0.16)
    tips = []
    for k, (h, a, up, long, r) in enumerate([(0.98, 0.1, 0.26, 92, 14), (0.98, 3.0, 0.24, 96, 14), (0.98, 1.5, 1.0, 44, 11), (0.88, 3.35, 0.16, 84, 10), (0.88, -0.22, 0.14, 88, 10)]):
        tips += branches(trunk[int(h * 69)], (math.cos(a), -0.18, up), long, r, bark, "far", 3, 20 + k, 0.32, 16, 0.2, 0.02, (3, 5))
    tips = np.array(tips)
    size = q.uniform(15, 25, len(tips))
    foliage(tips + [0, -4, 4], np.stack([size * 1.35, size, size * 0.62], -1), 5.0, 330, crowns[0], places[0], "far", 3, 0.30, (1.25, 1.05, 0.6))
    # Vines, and houses and bridges in its branches.
    for i in range(46):
        p = tips[q.integers(len(tips))] + [q.normal(0, 9), -9, -5]
        drop = q.uniform(8, 30)
        tube([p, p - [q.normal(0, 1), 0, drop / 2], p - [0, 0, drop]], 0.30, trunk_, "far", 5)
    for i, (dx, dz, r, h) in enumerate([(-34, 44, 8, 26), (34, 58, 8, 25), (-20, 74, 7, 22), (28, 24, 9, 28), (-54, 12, 9, 26), (62, 8, 9, 30), (0, 22, 11, 32)]):
        tower((cx + dx, far - 34 - (14 if dz < 30 else 0), level + dz - 4), r, h, wall, slate, glass, "cone" if i % 2 else "dome", 12, key=i, lit=0.6, steep=2.2)
    # Stairs and arches at its foot.
    for k in range(9):
        w = 120 - k * 9
        boxes([[cx + 2, far - 104 + k * 4.2, level + 0.6 + k * 1.9]], [[w, 5, 2.4]], [0], wall)
    for i, (where, away, s) in enumerate([(0.475, 560, 26), (0.56, 640, 30), (0.415, 600, 22), (0.84, 470, 24)]):
        x = across(where, away)
        t = np.linspace(0, np.pi, 24)
        broken = 24 if i % 2 else 16
        P = np.stack([x - s * 0.5 * np.cos(t), np.full(24, away), level + s * 0.55 + s * 0.52 * np.sin(t)], -1)[:broken]
        boxes(P, np.tile([s * 0.13, s * 0.22, s * 0.13], (broken, 1)), np.zeros(broken), wall)
        for e in (-1, 1):
            boxes([[x + e * s * 0.5, away, level + s * 0.20]], [[s * 0.17, s * 0.25, s * 0.80]], [0], wall)

    # Cliffs with waterfalls, and pieces of forest in the air.
    for i, (where, away, r, h) in enumerate([(0.695, 900, 100, 105), (0.83, 1080, 120, 140), (0.60, 1200, 90, 80)]):
        x = across(where, away)
        for k in range(7):
            rock((x + q.normal(0, r * 0.5), away + q.normal(0, 26), level + h * 0.22), (r * q.uniform(0.3, 0.55), r * 0.4, h * q.uniform(0.6, 0.85)), cliff, i * 9 + k, "far", 6, rough=0.22)
        M_ = [(x + q.normal(0, r * 0.62), away - 12 + q.normal(0, 24), level + h * q.uniform(0.70, 0.98)) for _ in range(20)]
        foliage(M_, [(q.uniform(12, 22),) * 2 + (q.uniform(9, 14),) for _ in M_], 6.0, 170, crowns[2], places[2], "far", 40 + i, 0.3)
        waterfall((x + r * 0.10, away - r * 0.62, level + h * 0.86), r * 0.085, h * 0.86, white, key=i)
    for i, (where, away, high, r) in enumerate([(0.55, 1050, 120, 36), (0.765, 1300, 172, 46), (0.93, 900, 96, 36)]):
        x = across(where, away)
        floating((x, away, high), r, cliff, floor, key=i * 4 + 1, deep=1.0)
        M_ = [(x + q.normal(0, r * 0.42), away + q.normal(0, r * 0.4), high + r * 0.34) for _ in range(9)]
        foliage(M_, [(r * 0.26, r * 0.26, r * 0.28)] * 9, 4.2, 200, crowns[1], places[1], "far", 60 + i, 0.3)
        if i == 1:
            waterfall((x - r * 0.3, away - r * 0.9, high), r * 0.09, 120, white, key=7)

    # The woods, near and far. Each kind of tree is made once and stands in many places.
    kinds = []
    for k in range(4):
        before = set(bpy.data.objects)
        tip = branches((0, 0, -1), (0, 0, 1), 12, 0.95, trunk_, "kind", 3, 70 + k, 0.24, 12, 0.18, 0.10, (3, 5))
        tip = np.array(tip) + [0, 0, 0.5]
        s = q.uniform(2.4, 4.0, len(tip))
        foliage(tip, np.stack([s * 1.2, s * 1.2, s * 0.85], -1), 0.85, 210, crowns[k % 3], places[k % 3], "kind", 80 + k, 0.28, (1.2, 1.05, 0.7))
        new = [o for o in bpy.data.objects if o not in before]
        for o in new:
            o.select_set(True)
        bpy.context.view_layer.objects.active = new[0]
        bpy.ops.object.join()
        joined = bpy.context.view_layer.objects.active
        bpy.ops.object.select_all(action="DESELECT")
        kinds.append(joined.data)
        bpy.data.objects.remove(joined)
    for i in range(900):
        away = 330 + 1400 * q.random() ** 1.3
        where = q.uniform(-0.12, 1.12)
        if (-0.02 < where < 0.30 and away < 1010) or away < 360:
            continue
        x = across(where, away)
        z = Z[min(int((away - 60) / c), Z.shape[0] - 1), int(np.clip((x + 2900) / c, 0, Z.shape[1] - 1))]
        s = q.uniform(0.75, 1.25) * (1 + away / 1500)
        place(kinds[i % 4], "far", None, Matrix.Translation((x, away, z)) @ Euler((0, 0, q.uniform(0, 6.28))).to_matrix().to_4x4() @ Matrix.Diagonal((s, s, s * q.uniform(0.9, 1.25), 1)))
    for i, (where, away, s) in enumerate([(-0.03, 130, 1.9), (-0.01, 190, 1.4), (0.965, 160, 1.7), (1.04, 125, 1.9), (0.90, 290, 1.3), (0.30, 300, 1.15), (0.62, 520, 1.1), (0.52, 620, 1.1), (0.73, 460, 1.0)]):
        place(kinds[i % 4], "mid", None, Matrix.Translation((across(where, away), away, level - 1)) @ Euler((0, 0, i)).to_matrix().to_4x4() @ Matrix.Diagonal((s, s, s * 1.15, 1)))

    sky("DaySkyHDRI062B", 180, 1.0, (0.92, 1.0, 0.82))
    sun((-0.72, -0.10, 0.62), 4.6, (1.0, 0.92, 0.64), 1.2)
