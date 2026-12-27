"""Island: the floor of a drowned observatory, with the sea washing over its broken edge."""
from kit import *

SEED, WATER = 23, -0.16
LAMPS = []
LOOK = dict(dark=(0.80, 0.98, 1.12), light=(1.04, 1.0, 0.94), gain=0.74, rich=1.22, air=3600, haze=(0.42, 0.60, 0.74), sky=0.85, world=1.0, front=0.35, slab=("Rock058", (0.62, 0.72, 0.80)))


def ground(fine):
    X, Y = ground_grid(fine)
    shape = X.shape
    mx, my = 0.0, -0.35
    wob = 0.018 * fbm(shape, 0.8 / fine, 4)
    x, y = X - mx + wob, Y - my + 0.018 * fbm(shape, 0.8 / fine, 4)
    r, a = np.hypot(x, y), np.arctan2(y, x) % (2 * np.pi)
    # Rings of curved slabs around the instrument in the middle.
    first, wide = 3.75, 0.98
    ring = np.floor((r - first) / wide).astype(int)
    ring = np.clip(ring, -1, 14)
    count = np.maximum(np.round(2 * np.pi * (first + (ring + 0.5) * wide) / 1.55), 1)
    part = (a / (2 * np.pi) * count + (ring * 0.37) % 1) % count
    slab = np.floor(part).astype(int)
    f = part - slab
    across_ = np.minimum(f, 1 - f) * 2 * np.pi * r / count
    along_ = np.minimum((r - first) - ring * wide, wide - ((r - first) - ring * wide))
    gap = np.where(ring < 0, 9, np.minimum(across_, along_)).astype(np.float32)
    number = (ring + 1) * 97 + slab
    seeds = 97 * 17
    # Where each slab is, to break the outer ones as a whole.
    rr = first + (ring + 0.5) * wide
    aa = (slab + 0.5 - (ring * 0.37) % 1) / count * 2 * np.pi
    sx, sy = mx + rr * np.cos(aa), my + rr * np.sin(aa)
    out = np.where(ring < 0, -1, edge(sx, sy, 0.80, 3.7))
    noise = rng.normal(0, 1, (4, seeds)).astype(np.float32)
    lift = 0.016 * noise[0][number] + step(-0.03, 0.07, out) * (0.13 * noise[1][number] - 0.10)
    pool = (noise[2][number] > 1.45) & (ring >= 1)
    lift = lift - 0.115 * pool
    lost = out + 0.035 * noise[3][number] > 0.075
    tilt = 0.02 + 0.10 * step(0.0, 0.08, out)
    Z = lift + tilt * noise[1][number] * (x - rr * np.cos(aa)) + tilt * noise[2][number] * (y - rr * np.sin(aa))
    worn = fbm(shape, 0.45 / fine, 6, 0.55)
    Z = np.where(ring < 0, 0.0, Z) + 0.010 * worn
    Z -= 0.075 * (1 - np.clip(gap / 0.05, 0, 1)) ** 2 + 0.16 * step(0.016, 0.0, gap)
    chip = cells(X + 0.1 * worn, Y + 0.1 * worn, np.stack([rng.uniform(-13, 13, 260), rng.uniform(-7, 10, 260)], -1))[0]
    Z -= 0.03 * np.exp(-((chip / 0.010) ** 2)) * step(-0.2, 0.3, fbm(shape, 3 / fine, 3))

    def stars(lines, circle):
        circle(2.35, 0.05), circle(1.35, 0.03, (0.35, 0.15)), circle(0.30, 0.06)
        for i in range(24):
            b = i * np.pi / 12
            lines(np.array([[math.cos(b), math.sin(b)]]) * np.array([[2.35], [2.35 + (0.24 if i % 6 else 0.36)]]), 0.03)
        q = np.random.default_rng(3)
        p = np.stack([q.uniform(-1.6, 1.6, 26), q.uniform(-1.6, 1.6, 26)], -1)
        p = p[np.hypot(*p.T) < 2.1]
        for i, s in enumerate(p):  # stars, some of them joined
            circle(0.035, 0.05, s)
            if i % 3:
                near_ = p[np.argsort(np.hypot(*(p - s).T))[1]]
                lines([s, near_], 0.018)

    carve = carving(X, Y, (mx, my), 3.5, 36, stars)
    disc = step(3.74, 3.69, r)
    Z = Z * (1 - disc) + (0.03 + 0.006 * worn - 0.040 * carve) * disc
    # The sea floor, sand and stones, rises to the broken edge.
    far = edge(X, Y, 0.80, 3.9) + 0.02 * fbm(shape, 1.6 / fine, 4)
    bed = -0.30 - 4.6 * np.clip(far - 0.03, 0, 1) + 0.10 * fbm(shape, 1.4 / fine, 5) + 0.012 * np.sin((X * 1.2 + Y * 2.0 + 0.8 * fbm(shape, 2 / fine, 3)) * 9)
    gone = cv2.GaussianBlur(lost.astype(np.float32), (0, 0), 0.02 / fine)
    Z = np.where(lost, np.minimum(bed, Z - 0.05), Z)
    Z = np.maximum(Z, bed)
    sand = np.clip((Z < bed + 0.004) * 1.0, 0, 1)
    sand = cv2.GaussianBlur(sand.astype(np.float32), (0, 0), 1.2)
    deep = np.clip(WATER - Z, 0, None)
    # Cracks are too narrow for waves.
    deep = np.clip(np.minimum(deep, 1.6 * cv2.GaussianBlur(deep, (0, 0), 0.07 / fine)) - 0.02, 0, None)
    keep = (sy < 4.15 + 0.25 * noise[0][number] + 1.0 * step(0.55, 0.85, np.abs(sx) / 12)) | (ring < 0)
    keep &= Y < 5.0 + 0.3 * worn
    green = step(0.10, -0.12, Z) * step(-0.2, 0.7, fbm(shape, 0.9 / fine, 5) + 0.5 * step(0.05, 0.0, gap)) * (1 - sand) * step(-0.28, 0.02, far)
    tone = np.where(ring < 0, 0.80, 0.90 + 0.13 * noise[3][number]) * (1 - 0.35 * step(0.02, -0.10, Z))
    gy, gx = np.gradient(cv2.GaussianBlur(far, (0, 0), 0.5 / fine))
    size = np.maximum(np.hypot(gx, gy), 1e-6)
    pools = (1 - gone) * (far < 0.06)
    return dict(X=X, Y=Y, Z=Z, keep=keep, tone=tone, sand=sand, green=green, disc=disc,
                flow=np.clip(deep / 1.0, 0, 1), way=(-gx / size * 0.5, -gy / size * 0.5), runes=carve * disc,
                wet=np.clip(0.35 + 0.45 * step(0.10, -0.08, Z) + 0.2 * step(0.04, 0.0, gap) + 0.15 * worn, 0, 1) * (1 - 0.35 * disc))


def stage(fine=0.0125):
    seed(SEED)
    reset()
    g = ground(fine)
    q = np.random.default_rng(8)
    floor = material("floor", [("Rock058", 3.4, (0.92, 0.98, 1.0), 1.05, None), ("Marble012", 3.4, (0.42, 0.52, 0.60), 0.85, "disc"), ("Rock063", 1.8, (0.55, 0.75, 0.55), 0.8, "green"), ("Ground080", 2.4, (1.0, 0.94, 0.80), 0.95, "sand")], 0.035, 0.85, extra=tinted)
    land("floor", g["X"], g["Y"], g["Z"], floor, "ground", {"tone": gray(g["tone"]), "disc": g["disc"], "green": g["green"], "sand": g["sand"]}, g["keep"])
    stone = material("stone", [("Rock058", 2.2, (0.95, 1.0, 1.0), 1.15, None), ("Rock063", 1.5, (0.6, 0.8, 0.6), 0.8, "up")], 0.07)
    marble = material("marble", [("Marble012", 2.4, (0.78, 0.86, 0.90), 0.9, None), ("Rock063", 1.2, (0.55, 0.72, 0.55), 0.7, "up")], 0.03)
    brass = material("brass", [("Metal046B", 0.9, (1.0, 0.66, 0.30), 1.5, None)], 0.008, 1.2, 0.55)
    green_brass = material("old brass", [("Metal048A", 1.1, (0.17, 0.50, 0.70), 1.1, None)], 0.010, 1.4, 0.3)
    glow = plain("crystal", (0.10, 0.62, 1.0), 0.15, 0, 1.7)
    coral = plain("coral", (0.72, 0.20, 0.17), 0.7)
    pale = plain("shell", (0.78, 0.66, 0.54), 0.35)

    # The great instrument, fallen to one side.
    ax, ay, az, R = -11.0, 1.6, 0.85, 1.25
    t = np.linspace(0, 2 * np.pi, 120)
    from mathutils import Euler
    for i, (rx, ry, size, thick, m) in enumerate([(0.35, 0.25, 1.0, 0.075, brass), (1.75, 0.35, 0.93, 0.06, green_brass), (0.9, 1.15, 0.86, 0.05, brass), (1.35, -0.75, 1.10, 0.045, green_brass), (0.55, -0.35, 0.60, 0.04, brass)]):
        ring = np.stack([np.cos(t), np.sin(t), 0 * t], -1) * R * size @ np.array(Euler((rx, ry, i)).to_matrix()).T + [ax, ay, az]
        tube(ring, thick, m, sides=14, squash=2.0)
        if i < 3:
            for k in range(0, 120, 5):
                rock(ring[k], thick * 1.25, brass, k, detail=1, cuts=4)
    axis = np.array(Euler((0.35, 0.25, 0)).to_matrix()) @ np.array([0, 0, 1.0])
    tube(np.array([ax, ay, az]) + np.outer(np.linspace(-1.35, 1.35, 12) * R, axis), 0.05, brass, sides=12)
    v, f = sphere(5)
    mesh("orb", v * 0.42 + [ax, ay, az], f, glow, light="fire")
    lathe([(0.95, -0.5), (0.9, 0.0), (0.62, 0.10), (0.5, 0.30), (0.62, 0.42), (0.40, 0.5), (0, 0.5)], marble, (ax, ay, -0.3), 40, bumps=0.03)

    # Columns that held up its roof.
    def column(x, y, tall, r, lean, key):
        k = np.linspace(0, 1, 40)
        body = [(r * 1.35, -0.6, 0), (r * 1.35, 0.10, 0), (r * 1.2, 0.18, 0), (r * 1.05, 0.24, 0)] + [(r * (1 - 0.10 * s), 0.26 + (tall - 0.26) * s, 1) for s in k] + [(r * 0.72, tall + 0.03, 1), (r * 0.3, tall - 0.05, 0), (0, tall, 0)]
        lathe(body, marble, (x, y, -0.05), 96, flutes=18, depth=0.10, tilt=lean, bumps=0.035, key=key)

    column(11.9, 3.3, 2.2, 0.52, (0.03, 0.05, 0), 1)
    column(11.0, 1.9, 1.3, 0.52, (0.0, 0.16, 0), 2)
    column(-12.8, 4.5, 3.0, 0.55, (-0.02, -0.08, 0), 3)
    column(12.3, 4.5, 3.6, 0.55, (0, 0.05, 0), 5)
    column(-6.2, 4.35, 0.32, 0.48, (0.05, 0.02, 0), 4)
    column(5.6, 4.35, 0.30, 0.48, (0.02, -0.05, 0), 6)
    from kit import lathe as turn_
    k = np.linspace(0, 1, 40)
    drum = [(0, 0, 0), (0.44, 0.0, 0)] + [(0.47 - 0.04 * s, 0.02 + 2.3 * s, 1) for s in k] + [(0.40, 2.36, 0), (0, 2.36, 0)]
    turn_(drum, marble, (8.6, -0.8, 0.12), 96, flutes=18, depth=0.10, tilt=(math.pi / 2 - 0.05, 0, 0.75), bumps=0.03, key=9)

    for i, (x, y, s) in enumerate([(-12.0, 1.6, 0.9), (-10.4, -1.2, 0.75), (-9.6, -3.6, 0.8), (-9.0, -5.6, 1.0), (11.9, 0.2, 1.0), (10.0, -2.4, 0.7), (9.3, -4.6, 0.95), (-12.8, 3.4, 1.2), (12.9, 2.8, 1.1), (10.7, -3.6, 0.55), (-11.2, -2.4, 0.5)]):
        rock((x, y, -0.35), (s, s * 0.85, s * 0.75), stone, 20 + i, rough=0.13)
    for i in range(90):
        side = q.choice([-1, 1])
        y = q.uniform(-5.6, 5)
        s = q.uniform(0.04, 0.16)
        x = side * (10.3 + 0.41 * y) * q.uniform(0.80, 1.02)
        rock((x, y, -0.35 - 0.2 * q.random()), (s, s, s * 0.7), stone, i, "ground", 3)
    for i, (x, y, s) in enumerate([(9.9, 1.0, 0.55), (-10.1, 0.5, 0.42), (-9.2, -2.3, 0.40), (9.2, -1.7, 0.36), (10.4, 4.0, 0.40), (-10.4, 4.1, 0.34), (8.4, -5.0, 0.45)]):
        crystal((x, y, -0.15), s, glow, i + 3)
        lamp((x, y, 0.55), 26 * s, (0.15, 0.62, 1.0), 0.2)
    lamp((ax, ay, az + 0.1), 60, (0.15, 0.62, 1.0), 0.45)
    for i, (x, y) in enumerate([(-9.9, -0.4), (10.2, -1.0), (-8.8, -4.6), (9.0, -3.5), (11.2, 1.1)]):
        for k in range(5):
            branches((x + q.normal(0, 0.12), y + q.normal(0, 0.12), -0.35), (q.normal(0, 0.5), q.normal(0, 0.5), 1), 0.34, 0.045, coral, depth=2, key=i * 9 + k, gnarl=0.35, sides=8, fork=(2, 4))
    for i, (x, y, s) in enumerate([(-8.35, -0.9, 0.24), (8.9, 0.35, 0.2), (7.9, -3.9, 0.22), (-8.1, -3.4, 0.17)]):
        t = np.linspace(0, 7.5 * np.pi, 130)
        grow = np.exp(-t * 0.115)
        path = np.stack([np.cos(t) * grow, np.sin(t) * grow, (1 - grow) * 2.1], -1) * s
        path = path @ np.array(Euler((1.2, 0.3, i * 1.7)).to_matrix()).T
        tube(path + [x, y, 0.14], s * 0.62 * grow, pale, sides=18, bumps=0.05, size=0.1)

    for i, (x, y, z, s) in enumerate([(-6.2, -6.8, 3.0, 1.0), (6.4, -6.9, 3.1, 1.1), (7.5, -5.7, 3.1, 0.7)]):
        rock((x, y, z), (s, s * 0.8, s * 0.8), stone, 90 + i, "front")
    sky("DaySkyHDRI063B", 180, 1.05, (0.92, 0.98, 1.06), level=False, small=True)
    sun((-0.62, 0.55, 0.80), 3.6, (1.0, 0.93, 0.80), 1.2)
    return g


def world(fine=1.0):
    seed(7)
    reset(False)
    q = np.random.default_rng(2)
    stone = material("wall", [("Rock023", 70, (0.72, 0.80, 0.86), 1.1, None)], 1.2)
    cliff = material("cliff", [("Rock022", 60, (0.80, 0.84, 0.86), 1.6, None), ("Grass004", 40, (0.75, 0.95, 0.60), 1.5, "up")], 2.5)
    green = material("green", [("Grass004", 40, (0.80, 1.0, 0.62), 1.7, None), ("Moss002", 60, (0.9, 1, 0.8), 1.2, "up")], 1.5)
    copper = material("copper", [("Metal048A", 40, (0.20, 0.62, 0.92), 1.25, None)], 0.5, 1.2, 0.2)
    white = plain("falls", (0.80, 0.93, 1.0), 1, 0, 1.6)
    glass = plain("window", (0.30, 0.75, 1.0), 1, 0, 4)
    sail = plain("sail", (0.85, 0.80, 0.70), 0.9)
    wood = plain("wood", (0.10, 0.06, 0.04), 0.8)

    # The sea, down to the horizon.
    sea = bpy.data.materials.new("sea")
    sea.use_nodes = True
    n = Nodes(sea.node_tree)
    sea.node_tree.nodes.clear()
    at = n("Mapping", n("NewGeometry", out="Position"), inputs={"Scale": (0.012, 0.030, 0.02)})
    waves = n("TexNoise", at, inputs={"Scale": 3.0, "Detail": 9.0, "Roughness": 0.62})
    n("OutputMaterial", n("BsdfPrincipled", inputs={"Base Color": (0.012, 0.10, 0.15, 1), "Roughness": 0.16, "Normal": n("Bump", inputs={"Strength": 0.6, "Distance": 5.0, "Height": waves})}))
    level = -30.0
    mesh("sea", [(-60000, 100, level), (60000, 100, level), (60000, 90000, level), (-60000, 90000, level)], np.array([[0, 1, 2, 3]]), sea, "far")

    # The drowned observatory: domes and halls that lean out of the water.
    far = 1150.0
    cx = across(0.13, far)

    def hall(x, y, r, h, lean, key, open_=True):
        a = np.linspace(0, 2 * np.pi, 72, endpoint=False)
        t = np.linspace(0, np.pi / 2, 24)
        lathe([(r * 1.12, -40), (r * 1.12, -2), (r * 1.06, 0), (r * 0.98, 1), (r * 0.98, h * 0.82), (r * 1.10, h * 0.88), (r * 1.10, h), (r * 0.96, h * 1.02)], stone, (x, y, level), 72, "far", tilt=lean)
        dome = [(r * 0.96 * math.cos(b), h * 1.02 + r * 0.92 * math.sin(b)) for b in t]
        # A slit is left open for the great glass.
        P = np.array(dome)
        V = np.stack([P[:, 0][:, None] * np.cos(a), P[:, 0][:, None] * np.sin(a), P[:, 1][:, None] * np.ones(72)], -1).reshape(-1, 3)
        from mathutils import Euler
        V = V @ np.array(Euler(lean).to_matrix()).T + [x, y, level]
        F = grid_faces(24, 72, True)
        if open_:
            j = F[:, 0] % 72
            F = F[~((j > 48) & (j < 54))]
        mesh("dome", V, F, copper, "far")
        lathe([(r * 0.08, h * 1.02 + r * 0.90), (r * 0.05, h * 1.02 + r * 1.2), (r * 0.09, h * 1.02 + r * 1.24), (0, h * 1.02 + r * 1.5)], copper, (x, y, level), 12, "far", tilt=lean)
        k = np.linspace(math.pi * 1.08, math.pi * 1.92, 11)
        boxes(np.stack([x + r * 1.02 * np.cos(k), y + r * 1.02 * np.sin(k), np.full(11, level + h * 0.42)], -1), np.tile([r * 0.05, r * 0.13, h * 0.50], (11, 1)), k, glass if key % 2 else wood, "far", "fire" if key % 2 else None)
        boxes(np.stack([x + r * 1.05 * np.cos(k + 0.12), y + r * 1.05 * np.sin(k + 0.12), np.full(11, level + h * 0.42)], -1), np.tile([r * 0.10, r * 0.07, h * 0.84], (11, 1)), k + 0.12, stone, "far")

    hall(cx, far, 62, 62, (0.0, -0.05, 0), 1)
    hall(cx - 118, far + 40, 34, 48, (0.02, -0.11, 0), 0, False)
    hall(cx + 112, far - 30, 30, 34, (0.0, 0.09, 0), 1, False)
    tower((cx + 66, far + 40, level), 11, 128, stone, copper, glass, "dome", 24, key=3, lit=0.5)
    tower((cx - 62, far + 60, level), 9, 100, stone, copper, glass, "dome", 24, key=4, lit=0.4)
    tower((cx + 160, far + 80, level), 8, 66, stone, copper, glass, "cone", 24, key=5, lit=0.4)
    # Rings of the largest instrument stand over it.
    t = np.linspace(0, 2 * np.pi, 160)
    from mathutils import Euler
    for i, (rx, ry, s) in enumerate([(1.35, 0.25, 118), (1.05, -0.55, 100)]):
        ring = np.stack([np.cos(t), np.sin(t), 0 * t], -1) * s @ np.array(Euler((rx, ry, 0)).to_matrix()).T + [cx, far + 60, level + 88]
        tube(ring, 2.0, copper, "far", 10)

    # Islands in the sky, whose rivers fall into the sea.
    for i, (where, away, high, r, falls) in enumerate([(0.655, 1500, 86, 92, 2), (0.80, 2100, 150, 120, 1), (0.515, 2600, 190, 95, 1), (0.965, 1300, 62, 70, 1), (0.30, 2400, 176, 88, 1)]):
        x = across(where, away)
        floating((x, away, high), r, cliff, green, key=i * 5, deep=0.95)
        for k in range(falls):
            fx = x + r * (-0.38 + 0.72 * k)
            waterfall((fx, away - r * 0.92, high - r * 0.02), r * 0.13, high - level + 2, white, key=i * 3 + k)
        for k in range(26):
            a, d = q.uniform(0, 6.28), r * 0.72 * math.sqrt(q.random())
            s = q.uniform(3.0, 7.0) * r / 90
            rock((x + d * math.cos(a), away + d * math.sin(a), high + r * 0.12 + s * 0.6), (s, s, s * 1.2), green, i * 40 + k, "far", 3, rough=0.4)
        if i < 3:
            tower((x + r * 0.10, away, high + r * 0.08), r * 0.055, r * 0.42, stone, copper, glass, "dome", 16, key=i, lit=0.6)

    # Nearer: stacks of rock, an arch, and small boats.
    for i, (where, away, s, tall) in enumerate([(-0.01, 330, 34, 46), (0.26, 420, 20, 24), (0.93, 360, 30, 34), (1.01, 300, 34, 50), (0.62, 620, 22, 15), (0.46, 700, 20, 10)]):
        for j in range(5):
            rock((across(where, away) + q.normal(0, s * 0.4), away + q.normal(0, 14), level + tall * q.uniform(-0.2, 0.3)), (s * q.uniform(0.25, 0.5), s * 0.4, tall * q.uniform(0.5, 1.0) + 6), cliff, i * 10 + j, "mid", 5, rough=0.22)
    x = across(0.845, 420)
    tube(curve([(x - 30, 420, level - 6), (x - 26, 420, level + 20), (x, 420, level + 33), (x + 26, 420, level + 22), (x + 32, 420, level - 6)], 50), np.interp(np.linspace(0, 1, 50), [0, 0.5, 1], [11, 6, 13]), cliff, "mid", 40, 0.32, 9, 3)
    for i, (where, away, s) in enumerate([(0.47, 430, 7.0), (0.555, 640, 7.5), (0.72, 520, 6.5), (0.40, 820, 7)]):
        x, z = across(where, away), level
        lathe([(0, -0.10), (0.16, 0.0), (0.24, 0.16), (0.22, 0.18), (0, 0.17)], wood, (0, 0, 0), 20, "mid").matrix_world = __import__("mathutils").Matrix.Translation((x, away, z)) @ __import__("mathutils").Matrix.Diagonal((s * 2.2, s, s, 1))
        tube([(x, away, z), (x, away, z + s * 1.35)], s * 0.02, wood, "mid", 6)
        u, v = np.meshgrid(np.linspace(0, 1, 8), np.linspace(0, 1, 10))
        p = np.stack([x + s * 0.62 * u * (1 - v) + 0.02 * s, away - s * 0.22 * np.sin(u * 3.14) * (1 - v), z + s * (0.25 + 1.05 * v)], -1)
        mesh("sail", p.reshape(-1, 3), grid_faces(10, 8), sail, "mid")
        p[..., 0] = 2 * x - p[..., 0] + s * 0.10
        p[..., 2] = z + s * (0.25 + 0.75 * v)
        mesh("sail", p.reshape(-1, 3), grid_faces(10, 8), sail, "mid")

    sky("DaySkyHDRI063B", 195, 1.0, (0.90, 0.97, 1.05))
    sun((-0.70, -0.25, 0.60), 3.4, (1.0, 0.90, 0.74), 0.8)
