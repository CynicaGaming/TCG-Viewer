"""Mountain: a forge on basalt columns, between two rivers of lava, below a volcano."""
from kit import *

SEED, WATER = 11, -0.6
LOOK = dict(dark=(0.86, 0.84, 1.16), light=(1.10, 1.0, 0.90), gain=0.72, rich=1.3, air=5200, haze=(0.20, 0.085, 0.075), sky=1.5, world=2.4, front=0.35, slab=("Rock050", (0.42, 0.41, 0.45)))


LAMPS = [(-9.9, 0.9, 1.0, 0.050), (9.8, -1.6, 1.0, 0.050)]


def ground(fine):
    X, Y = ground_grid(fine)
    out = edge(X, Y)
    r = 0.62  # columns, six-sided on the whole
    seeds = np.array([((i + (j % 2) / 2) * r * 1.02, j * r * 0.885) for j in range(-13, 20) for i in range(-24, 25)])
    seeds = seeds + rng.normal(0, 0.055, seeds.shape)
    warp = 0.03
    gap, which, _ = cells(X + warp * fbm(X.shape, 0.5 / fine, 4), Y + warp * fbm(X.shape, 0.5 / fine, 4), seeds)
    far = edge(seeds[:, 0], seeds[:, 1]) + rng.normal(0, 0.028, len(seeds))
    top = rng.normal(0, 0.016, len(seeds))
    # Columns stand broken toward the sides, and then there is lava.
    top += step(0.0, 0.05, far) * rng.uniform(-0.30, 0.42, len(seeds))
    lost = far > 0.085 + rng.normal(0, 0.02, len(seeds))
    side = np.abs(seeds[:, 0]) / (10.3 + 0.41 * seeds[:, 1]) > 0.75
    top[lost & side] = -2.0
    back = (seeds[:, 1] > 4.2) & ~(lost & side)
    top[back] += rng.uniform(0.0, 0.9, back.sum()) * 0.2 * step(4.2, 5.4, seeds[back, 1])
    tilt = rng.normal(0, 0.03, (len(seeds), 2))
    Z = top[which] + tilt[which, 0] * (X - seeds[which, 0]) + tilt[which, 1] * (Y - seeds[which, 1])
    worn = fbm(X.shape, 0.4 / fine, 6, 0.55)
    round_ = np.clip(gap / 0.045, 0, 1)
    Z = Z - 0.085 * (1 - round_) ** 2 + 0.010 * worn
    Z -= np.where(gap < 0.012, 0.30, 0) * step(0.02, 0.0, gap)
    # The seal in the middle is one ground slab.
    d = np.hypot(X, (Y + 0.35))
    def star(lines, circle):
        circle(3.5 * 0.5, 0.05)
        a = np.arange(8) * 3 * 2 * np.pi / 7 + np.pi / 2
        lines(np.stack([np.cos(a), np.sin(a)], -1) * 3.5 * 0.5, 0.035)

    carve = carving(X, Y, (0, -0.35), 3.5, 40, star)
    disc = step(3.72, 3.66, d)
    flat = 0.035 + 0.006 * worn - 0.05 * step(3.55, 3.70, d) * disc
    crack = cells(X + 0.15 * fbm(X.shape, 1.0 / fine, 5), Y + 0.15 * fbm(X.shape, 1.0 / fine, 5), rng.uniform(-4, 4, (11, 2)))[0]
    flat -= 0.05 * np.exp(-((crack / 0.012) ** 2))
    Z = Z * (1 - disc) + (flat - 0.045 * carve) * disc
    lava = step(-0.55, -0.70, Z)
    level = -0.62 + 0.05 * fbm(X.shape, 1.6 / fine, 5)
    Z = np.maximum(Z, level - 0.02)
    glow = np.exp(-((gap / 0.02) ** 2)) * (1 - disc) * step(-0.16, 0.03, out + 0.10 * fbm(X.shape, 2.2 / fine, 4)) * (1 - lava)
    # The lava flows toward the viewer, turning around what stands in it.
    soft = cv2.GaussianBlur(lava, (0, 0), 0.30 / fine)
    gy, gx = np.gradient(soft)
    big = np.maximum(np.hypot(gx, gy), 1e-6)
    turn = np.sign(X)
    away = np.clip(big / np.percentile(big[lava > 0.5], 90), 0, 1)
    wx, wy = away * gy / big * turn * -1 * np.sign(-gx * X + 1e-9), -(0.45 + 0.55 * (1 - away))
    keep = (seeds[:, 1] < 3.75 + rng.normal(0, 0.25, len(seeds)) + 1.1 * step(0.55, 0.85, np.abs(seeds[:, 0]) / 12))[which]
    keep &= Y < 4.9 + 0.3 * worn
    return dict(keep=keep, flow=cv2.GaussianBlur(lava, (0, 0), 1.2), way=(wx, wy), runes=carve * disc, wet=0.25 * disc + 0.35 * step(0.02, -0.06, Z) * (1 - lava), X=X, Y=Y, Z=Z, lava=lava, glow=glow, carve=carve * disc, disc=disc, tone=rng.uniform(0.75, 1.2, len(seeds))[which] * (1 - disc) + 0.72 * disc)


def stage(fine=0.0125):
    seed(SEED)
    reset()
    g = ground(fine)

    floor = material("basalt", [("Rock050", 3.2, (0.80, 0.78, 0.82), 0.62, None), ("Marble016", 2.6, (0.75, 0.72, 0.80), 1.0, "disc")], 0.035, 0.85, extra=tinted)
    land("floor", g["X"], g["Y"], g["Z"], floor, "ground", {"tone": gray(g["tone"]), "disc": g["disc"]}, g["keep"])
    # Light from the lava and the cracks. The live shader draws the lava itself.
    hot = bpy.data.materials.new("hot")
    hot.use_nodes = True
    n = Nodes(hot.node_tree)
    hot.node_tree.nodes.clear()
    heat = n("TexNoise", n("NewGeometry", out="Position"), inputs={"Scale": 0.9, "Detail": 5.0})
    n("OutputMaterial", n("Emission", n.mix(n.ramp(heat, 0.35, 0.65), (1.0, 0.16, 0.02), (1.0, 0.42, 0.10)), n.math("MULTIPLY", n.ramp(heat, 0.3, 0.7), 9.0)))
    k = max(1, int(0.05 / fine))
    X, Y, L = g["X"][::k, ::k], g["Y"][::k, ::k], g["lava"][::k, ::k]
    f = grid_faces(*X.shape)
    f = f[(L.ravel()[f] > 0.5).any(1) & (Y.ravel()[f] < 4.6).all(1)]
    mesh("lava", np.stack([X, Y, np.full_like(X, -0.6)], -1).reshape(-1, 3), f, hot, "ground", light="fire")

    crag = material("crag", [("Rock035", 2.6, (0.95, 0.85, 0.80), 1.25, None), ("Rock033", 1.9, (1, 0.9, 0.85), 0.8, "up")], 0.09)
    column = material("column", [("Rock050", 2.0, (0.80, 0.77, 0.80), 0.75, None)], 0.04)
    iron = material("iron", [("Rock050", 0.9, (0.62, 0.62, 0.70), 0.85, None)], 0.010, 0.62, 0.75)
    bright = material("bright", [("Metal046B", 1.2, (0.80, 0.66, 0.46), 0.9, None)], 0.01, 0.7, 1.0)
    ember = plain("ember", (1.0, 0.22, 0.03), 1, 0, 5)

    # Bundles of broken columns rise at the sides and behind the floor.
    def bundle(x, y, count, spread, tall, key):
        r = np.random.default_rng(key)
        for i in range(count):
            a, d = r.uniform(0, 6.28), spread * math.sqrt(i / count)
            px, py = x + d * math.cos(a), y + d * math.sin(a)
            h = tall * (1 - 0.65 * d / spread) * r.uniform(0.75, 1.15)
            w = r.uniform(0.26, 0.36)
            lean = np.array([r.normal(0, 0.05), r.normal(0, 0.05) + 0.02, 0])
            block_ = [(w, -1.5), (w * 0.99, h * 0.4), (w * 0.97, h * 0.72), (w * 0.96, h - 0.04), (w * 0.88, h), (w * 0.4, h + r.uniform(-0.03, 0.05)), (0, h)]
            lathe(block_, column, (px, py, 0), 6, turn=r.uniform(0, 1), tilt=(lean[0], lean[1], 0), smooth=False)

    bundle(-12.6, 4.0, 34, 1.7, 0.8, 1)
    bundle(12.8, 4.2, 34, 1.7, 0.9, 2)
    bundle(-10.6, -0.2, 14, 1.0, 0.95, 3)
    bundle(10.7, 0.6, 16, 1.1, 1.25, 4)
    bundle(-8.4, -5.2, 16, 1.2, 0.9, 5)
    bundle(8.7, -4.6, 16, 1.3, 1.0, 6)
    for i, (x, y, s) in enumerate([(-12.4, 2.4, 1.3), (12.6, 2.6, 1.3), (-10.8, -2.6, 0.8), (10.2, -2.2, 0.8)]):
        rock((x, y, 0.1 * s), (s, s * 0.85, s * (1.5 if y > 5 else 0.8)), crag, 40 + i, rough=0.16)
    for i in range(110):  # rubble at the foot of things
        a = rng.choice([-1, 1])
        y = rng.uniform(-5.5, 5.2)
        x = a * (10.3 + 0.41 * y) * rng.uniform(0.79, 0.90)
        s = rng.uniform(0.03, 0.13)
        rock((x, y, s * 0.4), (s, s, s * 0.8), column, i, detail=3, group="ground")

    # The anvil and its hammer, back on the left.
    ax, ay = -10.5, 2.9
    a = 0.5
    c, s_ = math.cos(a), math.sin(a)
    at = lambda x, y, z: (ax + x * c - y * s_, ay + x * s_ + y * c, z)
    block(at(0, 0, 0.16), (1.25, 0.85, 0.36), iron, (0, 0, a), chips=0.015, key=1)
    block(at(0, 0, 0.52), (0.62, 0.46, 0.5), iron, (0, 0, a), chips=0.012, key=2)
    block(at(0, 0, 0.93), (1.65, 0.62, 0.38), iron, (0, 0, a), chips=0.012, key=3)
    horn = [(0.20 * (1 - t**1.6) + 0.004, t * 0.95) for t in np.linspace(0, 1, 12)]
    from mathutils import Euler
    lathe(horn, iron, at(-0.80, 0, 0.93), 28, tilt=(0, -math.pi / 2, a))
    head = 0.42
    block(at(0.25, -0.02, 1.36), (0.98, 0.50, 0.48), bright, (0, 0.04, a + 0.9), chips=0.01, key=4)
    path = np.array([at(0.25 - 0.1 * math.sin(0.9), -0.02, 1.36)]) + np.linspace(0, 2.1, 20)[:, None] * np.array([-math.cos(a + 0.9 - math.pi / 2), -math.sin(a + 0.9 - math.pi / 2), -0.36])
    tube(path, 0.075, iron, sides=20, bumps=0.05)
    for t in (0.55, 0.95, 0.99):
        tube(path[int(t * 19)] + np.outer(np.linspace(-0.04, 0.04, 4), path[1] - path[0]) / 0.11, 0.1, bright, sides=20)

    # Braziers with coals. The flames are drawn live.
    for x, y in ((-9.9, 0.9), (9.8, -1.6)):
        bowl = [(0.05, 0.70), (0.30, 0.72), (0.46, 0.84), (0.52, 1.0), (0.55, 1.02), (0.55, 1.06), (0.50, 1.06), (0.42, 0.92), (0.0, 0.90)]
        lathe(bowl, iron, (x, y, 0), 48)
        for k in range(3):
            b = k * 2.094 + 0.4
            leg = curve([(x + 0.30 * math.cos(b), y + 0.30 * math.sin(b), 0.76), (x + 0.22 * math.cos(b), y + 0.22 * math.sin(b), 0.40), (x + 0.42 * math.cos(b), y + 0.42 * math.sin(b), 0.0)], 14)
            tube(leg, 0.045, iron, sides=12)
        for k in range(26):
            b, d = rng.uniform(0, 6.28), 0.42 * math.sqrt(rng.random())
            s = rng.uniform(0.05, 0.1)
            ob = rock((x + d * math.cos(b), y + d * math.sin(b), 0.95), (s, s, s), ember if k % 3 else column, k, detail=2)
            if k % 3:
                ob.lightgroup = "fire"
        lamp((x, y, 1.45), 300, (1.0, 0.42, 0.12), 0.25)

    # Great chains hang between the columns.
    def chain(points, size):
        path = curve(points, 400)
        long = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
        count = int(long[-1] / (size * 1.45))
        t = np.linspace(0, 2 * np.pi, 28, endpoint=True)
        for i in range(count):
            m = np.array([np.interp((i + 0.5) / count * long[-1], long, path[:, k]) for k in range(3)])
            q = np.array([np.interp((i + 0.6) / count * long[-1], long, path[:, k]) for k in range(3)]) - m
            q /= np.linalg.norm(q)
            u = np.cross(q, [0, 0, 1.0]); u /= np.linalg.norm(u)
            if i % 2:
                u = np.cross(q, u)
            ring = m + np.outer(np.cos(t) * size * 1.02, q) + np.outer(np.sin(t) * size * 0.60, u)
            tube(ring, size * 0.2, iron, sides=12)

    chain([(-12.4, 4.0, 0.9), (-11.4, 2.2, 0.4), (-10.6, 0.3, 0.95), (-10.3, -1.6, 0.2), (-9.4, -3.4, 0.25), (-8.6, -5.2, 0.9)], 0.17)
    chain([(12.4, 4.2, 1.0), (11.2, 2.6, 0.5), (10.8, 0.8, 1.2), (10.0, -1.2, 0.3), (9.3, -3.0, 0.3), (8.9, -4.6, 1.0)], 0.17)

    # Close to the eye and out of focus.
    for i, (x, y, z, s) in enumerate([(-6.0, -6.9, 3.2, 1.1), (-4.7, -7.4, 2.6, 0.9), (6.1, -6.9, 3.1, 1.2), (7.4, -5.6, 3.2, 0.8)]):
        rock((x, y, z), (s, s * 0.8, s), crag, 90 + i, "front")

    sky("EveningSkyHDRI040B", 200, 0.95, (0.55, 0.56, 0.86), level=False, small=True)
    sun((-0.55, 0.62, 0.72), 3.4, (1.0, 0.74, 0.52), 2.0)
    return g


def world(fine=1.0):
    seed(5)
    reset(False)
    rockface = material("slope", [("Rock035", 90, (0.62, 0.52, 0.50), 1.3, None), ("Rock031", 150, (0.60, 0.50, 0.50), 1.0, "ash")], 5)
    far_rock = material("cliff", [("Rock035", 26, (0.62, 0.54, 0.52), 1.2, None)], 1.4)
    hot = plain("hot", (1.0, 0.20, 0.03), 1, 0, 22)
    glass = plain("window", (1.0, 0.45, 0.12), 1, 0, 26)
    stone = material("wall", [("Bricks076C", 9, (0.55, 0.48, 0.48), 1.0, None)], 0.3)
    slate = plain("roof", (0.045, 0.035, 0.045), 0.6)

    # The volcano. Its top is a little left of the middle of the free part of the view.
    far = 2100.0
    cx = across(0.185, far)
    c = 2.0 / fine
    x, y = np.meshgrid(np.arange(-1150, 1150, c, np.float32), np.arange(-900, 900, c, np.float32))
    a = np.arctan2(y, x)
    r = np.hypot(x * 0.95, y) * (1 + 0.09 * fbm(x.shape, 420 / c, 3))
    z = 345 * np.exp(-((r / 300) ** 0.92)) + 80 * np.exp(-((r / 620) ** 2))
    gully = np.abs(np.sin(a * 9 + 1.6 * fbm(x.shape, 260 / c, 4))) ** 0.7
    z += 34 * (gully - 0.6) * step(30, 200, r) * step(900, 250, r)
    z += 34 * (ridged(x.shape, 300 / c, 6, 0.42) - 0.5) * step(20, 260, r)
    z, wear = erode(z, 1600000 * fine**2, c)
    rim = 214 + 7 * fbm(x.shape, 70 / c, 4)
    z = np.minimum(z, rim + 240 * step(48, 95, r)) - 50 * step(60, 36, r)
    base = -140.0
    land("volcano", x + cx, y + far, z + base, rockface, "far", {"ash": step(0.05, 0.5, wear / 3 + 0.2 * fbm(x.shape, 90 / c, 5))})
    height_at = lambda X, Y, z=z, c=c: float(z[int((Y - far + 900) / c), int((X - cx + 1150) / c)]) + base
    # Lava runs down where water would.
    soft = cv2.GaussianBlur(z, (0, 0), 5)
    gy, gx = np.gradient(soft)
    hotter = np.zeros(z.shape, np.uint8)
    for k, a in enumerate((3.75, 4.2, 4.55, 4.9, 5.35, 5.9)):
        p = np.array([98 * math.cos(a), 98 * math.sin(a)])
        path, d = [], np.array([math.cos(a), math.sin(a)])
        for _ in range((130, 330, 190, 420, 260, 150)[k]):
            i, j = int((p[1] + 900) / c), int((p[0] + 1150) / c)
            if not (2 < i < x.shape[0] - 3 and 2 < j < x.shape[1] - 3):
                break
            path.append([j, i])
            g = -np.array([gx[i, j], gy[i, j]])
            d = d * 0.72 + 0.28 * g / max(np.linalg.norm(g), 1e-6)
            d /= np.linalg.norm(d)
            p = p + d * 2.0
        for q in range(len(path) - 1):
            wide = (4.0, 7.5, 5.0, 8.5, 6.0, 4.0)[k] * (1 - 0.6 * q / len(path)) * (1 + 0.4 * math.sin(q * 0.23 + k)) / c
            cv2.line(hotter, path[q], path[q + 1], 255, max(1, round(wide)), cv2.LINE_AA)
    hotter[r < 44] = 255
    land("streams", x + cx, y + far, z + base + 0.9, hot, "far", keep=hotter > 100).lightgroup = "fire"
    lamp((cx, far - 10, 214 + base + 70), 9.0e7, (1.0, 0.30, 0.08), 30)

    # Ranges on both sides of it, each fainter than the one before.
    for k, (where, away, tall, wide) in enumerate([(0.86, 3300, 300, 1500), (0.62, 2700, 170, 1100), (0.40, 1700, 90, 800), (0.98, 1500, 165, 700)]):
        s = away / 2100 * 2.6 / fine
        x, y = np.meshgrid(np.arange(-wide, wide, s, np.float32), np.arange(-wide * 0.5, wide * 0.5, s, np.float32))
        shape = np.exp(-((x / wide / 0.55) ** 2) - (y / wide / 0.22) ** 2)
        z = tall * (1.7 * ridged(x.shape, wide * 0.5 / s, 6, 0.42) ** 1.3) * shape
        z, wear = erode(z, 400000 * fine**2, s, key=k)
        land("range", x + across(where, away), y + away, z - 95 - away * 0.004, rockface, "far", {"ash": step(0.05, 0.5, wear / 3)})

    # The fortress, on a spur below the peak.
    fx, fy = cx + 215, far - 300
    fz = height_at(fx, fy) + 20
    q = np.random.default_rng(4)
    rock((fx, fy, fz - 44), (108, 66, 44), far_rock, 9, "far", rough=0.2)
    for i, (dx, dy, tr, th, top) in enumerate([(0, 6, 13, 78, "cone"), (-24, 0, 9, 50, "cone"), (22, 2, 10, 56, "flat"), (-46, -4, 8, 34, "flat"), (45, -2, 8, 40, "cone"), (-11, -14, 7, 36, "flat"), (12, -13, 6, 30, "cone"), (66, 2, 6.5, 26, "flat"), (-66, 0, 6, 24, "cone")]):
        tower((fx + dx, fy + dy, fz - 6 - abs(dx) * 0.10), tr, th, stone, slate, glass, top, 8, key=i, lit=0.4)
    w = np.arange(-70, 71, 14.0)
    boxes(np.stack([fx + w, np.full_like(w, fy - 6), fz + 2 - np.abs(w) * 0.12], -1), np.tile([15, 6, 30], (len(w), 1)), np.zeros(len(w)), stone)
    boxes([[fx, fy - 21, fz - 2]], [[9, 3, 16]], [0], glass, light="fire")

    # Broken pieces of the peak hang in the air around it.
    for i in range(26):
        a, d = q.uniform(0, 6.28), q.uniform(95, 330)
        s = q.uniform(4, 13) * (1.5 if i < 6 else 0.8)
        px, pz = cx + d * math.cos(a) * 1.1, 175 + base + 60 * abs(math.sin(a)) + q.uniform(-35, 40)
        rock((px, far - 260 + q.uniform(-60, 60), pz), (s, s * 0.8, s * q.uniform(1.0, 1.8)), far_rock, i + 60, "far", 4, rough=0.2)

    # Nearer: dark teeth of rock, and a long bridge between them.
    for i, (where, away, s, tall) in enumerate([(-0.02, 420, 55, 60), (0.27, 500, 34, 30), (0.52, 620, 40, 17), (0.70, 560, 36, 30), (0.93, 450, 46, 52), (1.03, 400, 50, 66), (0.40, 700, 44, 12), (0.80, 520, 30, 24), (0.18, 600, 40, 16)]):
        for j in range(5):
            rock((across(where, away) + q.normal(0, s * 0.45), away + q.normal(0, 20), -70 + tall * q.uniform(-0.2, 0.2)), (s * q.uniform(0.25, 0.5), s * 0.4, tall * q.uniform(0.5, 1.0) + 50), far_rock, i * 10 + j, "mid", 5, rough=0.24)
    a, b = across(0.70, 560), across(0.935, 460)
    spans = 11
    for i in range(spans + 1):
        t = i / spans
        px, py = a + (b - a) * t, 560 - 100 * t
        lathe([(4.2, -60), (2.6, -14), (2.3, -1.5), (3.2, 0.5), (3.2, 2.0), (0, 2.0)], stone, (px, py, 0), 8, "mid", smooth=False)
        if i < spans:
            u = np.linspace(0, math.pi, 12)
            w = (b - a) / spans
            boxes(np.stack([px + w / 2 - w / 2 * np.cos(u), py - 50 / spans * (1 - np.cos(u)), -11 + 8.5 * np.sin(u)], -1), np.tile([w * 0.17, 3.6, 2.4], (12, 1)), np.full(12, math.atan2(-100, b - a)), stone, "mid")
            boxes([[px + w / 2, py - 50 / spans, 0.2]], [[math.hypot(w, 100 / spans) + 0.4, 4.6, 2.6]], [math.atan2(-100, b - a)], stone, "mid")
        if i % 3 == 1:
            tower((px, py, 2), 1.9, 9, stone, slate, glass, "cone", 8, "mid", i, 0.7, 2)

    sky("EveningSkyHDRI040B", 185, 1.5, (0.80, 0.52, 0.54))
    sun((-0.80, 0.10, 0.36), 6.5, (1.0, 0.62, 0.42), 1.5)
