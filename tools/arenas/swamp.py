"""Swamp: the floor of a sunken crypt, in the ribs of something that died long before it was dug."""
from kit import *

SEED, WATER = 47, -0.10
LAMPS = [(-7.5, 3.55, 0.62, 0.013), (-7.15, 3.35, 0.45, 0.011), (7.35, 3.75, 0.66, 0.013), (7.75, 3.55, 0.48, 0.011), (-9.15, -0.55, 0.42, 0.011), (9.35, 0.10, 0.44, 0.011), (8.95, -3.1, 0.42, 0.012), (-8.65, -3.4, 0.42, 0.012)]
LOOK = dict(dark=(0.98, 0.90, 1.16), light=(1.02, 1.02, 0.90), gain=0.86, rich=1.12, air=900, haze=(0.120, 0.125, 0.130), sky=0.60, world=0.8, front=0.5, slab=("Rock059", (0.42, 0.44, 0.42)))


def ground(fine):
    X, Y = ground_grid(fine)
    shape = X.shape
    wx, wy = X + 0.035 * fbm(shape, 1.0 / fine, 5), Y + 0.035 * fbm(shape, 1.0 / fine, 5)
    # Long gravestones laid in rows, a few of them carved.
    high = 1.02
    row = np.floor(wy / high)
    long = 1.7 + 0.5 * np.sin(row * 2.7)
    shift = (row * 0.41) % 1
    col = np.floor(wx / long + shift)
    fx, fy = (wx / long + shift - col) * long, (wy / high - row) * high
    gap = np.minimum(np.minimum(fx, long - fx), np.minimum(fy, high - fy)).astype(np.float32)
    number = ((col + 40) * 53 + (row + 20) * 11).astype(int) % 3001
    noise = rng.normal(0, 1, (5, 3001)).astype(np.float32)
    sx, sy = (col - shift + 0.5) * long, (row + 0.5) * high
    out = edge(sx, sy, 0.80, 3.8)
    worn = fbm(shape, 0.5 / fine, 6, 0.56)
    sunk = step(1.05, 1.5, noise[1][number]) * 0.16 + step(-0.05, 0.10, out) * (0.10 + 0.16 * np.abs(noise[2][number]))
    tilt = 0.018 + 0.09 * step(-0.02, 0.10, out)
    Z = 0.018 * noise[0][number] - sunk + tilt * noise[2][number] * (fx - long / 2) + tilt * noise[3][number] * (fy - high / 2) + 0.012 * worn
    Z -= 0.09 * (1 - np.clip(gap / 0.06, 0, 1)) ** 1.6 + 0.09 * step(0.022, 0.0, gap)
    rim = (np.abs(gap - 0.13) < 0.018) * (noise[4][number] > 0.75) * 0.02
    Z -= cv2.GaussianBlur(rim.astype(np.float32), (0, 0), 0.8)
    crack = cells(X + 0.25 * worn, Y + 0.25 * fbm(shape, 0.7 / fine, 5), np.stack([rng.uniform(-13, 13, 70), rng.uniform(-7, 10, 70)], -1))[0]
    Z -= 0.045 * np.exp(-((crack / 0.012) ** 2)) * step(-0.2, 0.4, fbm(shape, 2.6 / fine, 3))

    def moons(lines, circle):
        # The moon through its phases, and a crescent in the middle.
        for i in range(8):
            a = i * math.pi / 4
            c = np.array([math.cos(a), math.sin(a)]) * 2.05
            circle(0.23, 0.035, c)
            if i % 4:
                d = 0.15 * (1 if i < 4 else -1) * (1.2 - 0.5 * (i % 4 == 2))
                circle(0.23, 0.030, c + [d, 0], *( (math.pi * 0.62, math.pi * 1.38) if d > 0 else (-math.pi * 0.38, math.pi * 0.38)))
        circle(1.15, 0.055), circle(0.92, 0.045, (0.36, 0.10))
        for i in range(16):
            a = i * math.pi / 8 + 0.2
            c = np.array([math.cos(a), math.sin(a)])
            lines(np.array([c * 1.30, c * (1.48 if i % 2 else 1.62)]), 0.035)

    carve = carving(X, Y, (0, -0.35), 3.5, 38, moons)
    d = np.hypot(X, Y + 0.35)
    disc = step(3.74, 3.68, d + 0.03 * worn)
    Z = Z * (1 - disc) + (-0.015 + 0.010 * worn - 0.042 * carve - 0.045 * np.exp(-((crack / 0.012) ** 2))) * disc
    far = edge(X, Y, 0.80, 3.9) + 0.03 * fbm(shape, 1.6 / fine, 5)
    mud = -0.20 - 1.1 * step(0.05, 0.30, far) + 0.07 * fbm(shape, 0.8 / fine, 6)
    lost = out + 0.04 * noise[3][number] > 0.10
    Z = np.where(lost, np.minimum(mud, Z), Z)
    Z = np.maximum(Z, mud - 0.05)
    deep = np.clip(WATER - Z, 0, None)
    deep = np.clip(np.minimum(deep, 1.8 * cv2.GaussianBlur(deep, (0, 0), 0.06 / fine)) - 0.015, 0, None)
    green = np.clip(step(0.05, 0.0, gap) * step(-0.4, 0.4, fbm(shape, 1.1 / fine, 5)) + step(0.55, 1.15, fbm(shape, 1.5 / fine, 6) + 0.9 * step(-0.18, 0.05, far)), 0, 1) * (1 - 0.75 * disc) * step(-0.25, -0.06, Z)
    earth = cv2.GaussianBlur(np.clip((Z < mud + 0.01) * 1.0, 0, 1).astype(np.float32), (0, 0), 1.2)
    keep = Y < 4.55 + 0.25 * worn
    tone = np.where(disc > 0.5, 0.88, 0.90 + 0.14 * noise[1][number]) * (1 - 0.3 * step(0.0, -0.14, Z))
    zero = np.zeros(shape, np.float32)
    return dict(X=X, Y=Y, Z=Z, keep=keep, tone=tone, green=green, earth=earth, disc=disc,
                flow=np.clip(deep, 0, 1), way=(0.10 * np.ones_like(zero), -0.06 * np.ones_like(zero)), runes=carve * disc,
                wet=np.clip(0.42 + 0.45 * step(0.06, -0.08, Z) + 0.28 * worn, 0, 1) * (1 - 0.7 * green), far=far)


def stage(fine=0.0125):
    seed(SEED)
    reset()
    g = ground(fine)
    q = np.random.default_rng(12)
    floor = material("floor", [("Rock059", 3.0, (1.02, 0.78, 1.16), 0.85, None), ("Rock060", 3.2, (0.70, 0.62, 0.80), 0.75, "disc"), ("Ground048", 1.8, (0.7, 0.75, 0.6), 0.7, "earth"), ("Moss002", 1.5, (0.95, 0.72, 0.50), 0.62, "green")], 0.04, 0.85, extra=tinted)
    land("floor", g["X"], g["Y"], g["Z"], floor, "ground", {"tone": gray(g["tone"]), "disc": g["disc"], "earth": g["earth"], "green": g["green"]}, g["keep"])
    bone = material("bone", [("Rock023", 1.7, (0.86, 0.76, 0.58), 1.15, None)], 0.03)
    grave = material("grave", [("Rock059", 1.9, (1.0, 0.84, 1.08), 1.0, None), ("Moss002", 1.1, (0.90, 0.72, 0.46), 0.7, "up")], 0.04)
    root = material("root", [("Bark001", 1.3, (0.50, 0.44, 0.40), 0.8, None), ("Moss002", 1.2, (0.55, 0.65, 0.35), 0.8, "up")], 0.06)
    iron = material("iron", [("Rock050", 0.9, (0.55, 0.55, 0.58), 0.7, None)], 0.01, 0.8, 0.7)
    wax = plain("wax", (0.66, 0.56, 0.38), 0.45)
    lily = plain("lily", (0.055, 0.110, 0.030), 0.45, sway=0.15)
    reed = grassy("reed")
    cap = plain("cap", (0.32, 1.0, 0.36), 0.5, 0, 0.9)

    # The ribs rise out of the water behind the crypt and arch over its corners.
    for side in (-1, 1):
        for i in range(5):
            y = 5.2 - i * 0.95
            x = side * (10.1 - 0.30 * i)
            s = 0.72 - 0.05 * i
            p = curve([(x + side * 1.9 * s, y + 0.4, -0.7), (x + side * 2.2 * s, y + 0.2, 1.2 * s), (x + side * 1.3 * s, y, 2.7 * s), (x - side * 0.6 * s, y - 0.2, 3.5 * s)], 46)
            r = 0.30 * s * np.interp(np.linspace(0, 1, 46), [0, 0.12, 0.6, 1], [1.35, 1.0, 0.85, 0.20])
            tube(p[: 46 - (14 if (i + side) % 3 == 0 else 0)], r[: 46 - (14 if (i + side) % 3 == 0 else 0)], bone, sides=26, bumps=0.10, size=0.35, key=i + 9, squash=0.62)
    # Its skull lies in the back corner.
    hx, hy, hz = -10.7, 2.9, 0.25
    v, f = sphere(6)
    a = np.arctan2(v[:, 0], -v[:, 1])
    w = v * [0.95, 1.55, 0.72]
    long = np.clip(-v[:, 1], 0, 1)
    w[:, 0] *= 1 - 0.50 * long**1.5
    w[:, 2] *= 1 - 0.35 * long
    w[:, 1] -= 0.75 * long**2
    for ex in (-0.44, 0.44):  # sockets
        d = np.linalg.norm((w - [ex, -0.70, 0.42]) * [1.0, 0.8, 1.0], axis=1)
        w -= np.array([ex * 0.4, 0.15, 1.0]) * (0.42 * np.exp(-((d / 0.25) ** 4)))[:, None]
        d = np.linalg.norm(w - [ex * 0.32, -1.85, 0.30], axis=1)
        w[:, 2] -= 0.16 * np.exp(-((d / 0.11) ** 4))
        d = np.linalg.norm((w - [ex, -0.62, 0.62]) * [1, 1.6, 1], axis=1)
        w[:, 2] += 0.13 * np.exp(-((d / 0.30) ** 2)) * (np.abs(w[:, 0] - ex) > 0.18)
    w *= (1 + 0.05 * lumps(v, 0.4, 5, 0.55, 5))[:, None]
    c, s_ = math.cos(0.75), math.sin(0.75)
    R = np.array([[c, -s_, 0], [s_, c, 0], [0, 0, 1]])
    mesh("skull", w * 1.05 @ R.T + [hx, hy, hz], f, bone)
    for ex in (-1, 1):
        p = curve([(ex * 0.62, 0.55, 0.45), (ex * 1.35, 0.85, 0.85), (ex * 1.75, 0.25, 1.35), (ex * 1.45, -0.65, 1.55)], 34) @ R.T * 1.05 + [hx, hy, hz]
        tube(p, 0.20 * np.linspace(1, 0.08, 34), bone, sides=22, bumps=0.10, size=0.2, key=3, ribs=0.10)
        for i in range(7):
            t_ = np.array([ex * (0.44 - 0.035 * i), -1.0 - 0.18 * i, -0.18]) @ R.T * 1.05 + [hx, hy, hz]
            lathe([(0.055, 0.1), (0.045, -0.05), (0, -0.26)], bone, t_, 10)

    # Gravestones and crosses that lean.
    def stone_(x, y, wide, tall, lean, kind, key):
        k = 22
        t = np.linspace(0, math.pi, k)
        top = np.stack([-np.cos(t) * wide / 2, tall + np.sin(t) * wide * (0.5 if kind == 0 else 0.75) * (1 if kind == 0 else np.abs(np.sin(t)) ** 0.4)], -1)
        out = np.r_[[(-wide / 2, -0.4)], top, [(wide / 2, -0.4)]]
        n = len(out)
        layers = []
        for dy, s in ((-0.10, 0.93), (-0.07, 1.0), (0.07, 1.0), (0.10, 0.93)):
            layers.append(np.stack([out[:, 0] * s, np.full(n, dy), out[:, 1] * s], -1))
        p = np.concatenate(layers)
        f = [tuple(r) for r in grid_faces(4, n)] + [tuple(range(n - 1, -1, -1)), tuple(range(3 * n, 4 * n))]
        from mathutils import Euler
        p = p @ np.array(Euler(lean).to_matrix()).T + [x, y, -0.05]
        mesh("grave", p, f, grave, "near", False)

    for i, (x, y, w_, t_, lean, kind) in enumerate([(-8.4, 4.2, 0.85, 0.95, (0.10, 0.10, 0.2), 0), (-6.3, 4.45, 0.75, 0.75, (-0.06, -0.14, -0.1), 1), (5.9, 4.45, 0.80, 0.85, (0.08, 0.10, 0.1), 1), (8.7, 4.35, 0.9, 1.05, (0.05, -0.12, -0.25), 0), (10.6, 1.5, 0.75, 0.8, (0.1, 0.16, -0.5), 0), (-10.1, -1.6, 0.7, 0.7, (0.08, -0.2, 0.6), 0), (9.9, -1.9, 0.7, 0.65, (0.12, 0.15, -0.4), 1), (-9.6, -4.4, 0.75, 0.6, (0.0, -0.12, 0.4), 1)]):
        stone_(x, y, w_, t_, lean, kind, i)
    block((-2.9, 4.5, 0.05), (1.9, 0.6, 0.5), grave, (0.03, 0.05, 0.05), key=2, chips=0.05)
    block((2.6, 4.55, 0.0), (1.4, 0.55, 0.42), grave, (-0.04, -0.09, -0.12), key=5, chips=0.05)

    # Candles, burned down to different heights. Their flames are drawn live.
    for x, y, z, _ in LAMPS:
        for dx, dy, h in ((0, 0, z - 0.06), (0.16, 0.07, z * 0.62), (-0.13, 0.10, z * 0.5), (0.05, -0.15, z * 0.38)):
            r = 0.065
            lathe([(r * 1.7, -0.25), (r * 1.6, 0.0), (r * 1.1, 0.06), (r, h * 0.6), (r * 1.05, h - 0.03), (r * 0.75, h), (r * 0.3, h - 0.025), (0, h - 0.025)], wax, (x + dx, y + dy, 0), 20, bumps=0.10, key=int(h * 99))
        lamp((x, y, z + 0.10), 13, (1.0, 0.56, 0.20), 0.06)

    # Roots come out of the water and creep over the stones.
    for i, (x, y, dx, dy, long, r) in enumerate([(-13, 0.4, 1, -0.15, 4.6, 0.30), (-12.6, -2.2, 1, 0.12, 4.3, 0.26), (-11.6, -4.6, 1, 0.30, 3.9, 0.26), (13, 2.2, -1, -0.22, 4.2, 0.28), (12.6, -0.8, -1, -0.10, 4.3, 0.28), (11.6, -4.0, -1, 0.15, 3.7, 0.26), (-13.0, 5.0, 1, -0.1, 4.2, 0.30), (13.2, 5.0, -1, -0.1, 4.0, 0.30)]):
        for k in range(3):
            path, p, d = [], np.array([x, y + (k - 1) * 0.35, -0.1]), np.array([dx, dy + (k - 1) * 0.25, 0.0])
            d /= np.linalg.norm(d)
            for s in range(24):
                path.append(p.copy())
                d = d + np.r_[q.normal(0, 0.16, 2), 0]
                d /= np.linalg.norm(d)
                p = p + d * long * (1 - 0.18 * k) / 24
                p[2] = 0.12 + 0.24 * abs(math.sin(s * 0.42 + i + k)) - 0.012 * s
            path = curve(path, 60)
            tube(path, r * (0.9 - 0.2 * k) * np.linspace(1, 0.10, 60), root, sides=20, bumps=0.24, size=0.3, key=i * 3 + k, ribs=0.06)

    # Lily pads, reeds and mushrooms.
    for i in range(130):
        side = q.choice([-1, 1])
        y = q.uniform(-6, 4.6)
        x = side * (10.3 + 0.41 * y) * q.uniform(0.87, 1.12)
        s, b = q.uniform(0.10, 0.26), q.uniform(0, 6.28)
        t = np.linspace(b + 0.25, b + 2 * np.pi - 0.05, 26)
        ring = np.stack([x + s * np.cos(t), y + s * np.sin(t), WATER + 0.012 + 0.012 * np.sin(t * 3)], -1)
        mesh("lily", np.r_[[(x, y, WATER + 0.006)], ring], [(0, k + 1, k + 2) for k in range(25)], lily)
    n = 2600
    side = q.choice([-1, 1], n)
    knot = q.integers(0, 26, n)
    ky, ku = q.uniform(-5.8, 4.6, 26), q.uniform(0.93, 1.10, 26)
    y = ky[knot] + q.normal(0, 0.22, n)
    x = side * ((10.3 + 0.41 * y) * ku[knot]) + q.normal(0, 0.20, n)
    t = q.uniform(0.5, 1.25, n)
    blades(np.stack([x, y, np.full(n, -0.25)], -1), t, q.normal(0, 0.20, (n, 2)) * t[:, None], np.full(n, 0.028), reed, "near", q.uniform(0.5, 1.2, (n, 1)) * np.array([[0.13, 0.17, 0.05]]), 6)
    for i, (x, y) in enumerate([(-9.0, 1.1), (9.4, 1.9), (-9.4, -2.3), (9.3, -4.4), (8.6, -1.1), (-8.0, 4.0), (6.7, 4.35)]):
        for k in range(8):
            px, py, s = x + q.normal(0, 0.2), y + q.normal(0, 0.16), q.uniform(0.05, 0.13)
            tube([(px, py, -0.1), (px + 0.02, py, s * 1.4), (px + 0.03, py, s * 2.6)], s * 0.18, wax, sides=8)
            t = np.linspace(0, np.pi / 2, 8)
            lathe([(s * math.cos(b), s * 2.4 + s * 0.8 * math.sin(b)) for b in t], cap, (px + 0.03, py, 0), 18, light="fire")
        lamp((x, y, 0.35), 5, (0.35, 1.0, 0.4), 0.12)
    # An iron cage hangs from the ribs.
    cx, cy, cz = 9.9, 3.15, 1.55
    for k in range(8):
        b = k * math.pi / 4
        p = curve([(cx, cy, cz + 0.72), (cx + 0.34 * math.cos(b), cy + 0.34 * math.sin(b), cz + 0.42), (cx + 0.36 * math.cos(b), cy + 0.36 * math.sin(b), cz - 0.30), (cx + 0.2 * math.cos(b), cy + 0.2 * math.sin(b), cz - 0.45)], 20)
        tube(p, 0.022, iron, sides=8)
    t = np.linspace(0, 2 * np.pi, 40)
    for z_, r_ in ((0.40, 0.35), (-0.30, 0.37)):
        tube(np.stack([cx + r_ * np.cos(t), cy + r_ * np.sin(t), np.full(40, cz + z_)], -1), 0.026, iron, sides=8)
    tube([(cx, cy, cz + 0.72), (cx, cy + 0.1, cz + 2.4)], 0.02, iron, sides=8)

    for i, (x, dx) in enumerate([(-7.2, 1), (7.3, -1), (-6.0, 1), (6.2, -1)]):
        branches((x, -7.4, 1.7), (dx * 0.55, 0.55, 0.6), 1.5, 0.15, root, "front", 3, 50 + i, 0.5, 10)

    sky("EveningSkyHDRI045B", 200, 1.2, (0.86, 0.92, 1.0), level=False, small=True)
    sun((-0.55, 0.62, 0.72), 1.7, (0.80, 0.92, 0.88), 3.0)
    return g


def world(fine=1.0):
    seed(13)
    reset(False)
    q = np.random.default_rng(6)
    bark = material("bark", [("Bark001", 26, (0.42, 0.38, 0.34), 0.7, None), ("Moss002", 30, (0.5, 0.6, 0.35), 0.8, "up")], 1.0)
    dark = material("dark bark", [("Bark001", 14, (0.32, 0.30, 0.27), 0.6, None)], 0.6)
    stone = material("wall", [("Bricks076C", 14, (0.62, 0.66, 0.62), 1.2, None)], 0.3)
    slate = material("slate", [("Rock059", 20, (0.35, 0.38, 0.36), 0.8, None)], 0.4)
    glass = plain("window", (0.62, 1.0, 0.36), 1, 0, 7)
    light = plain("lantern", (1.0, 0.62, 0.20), 1, 0, 16)
    level = -22.0

    # Black water with islets, all the way back.
    pool = bpy.data.materials.new("pool")
    pool.use_nodes = True
    b = pool.node_tree.nodes["Principled BSDF"].inputs
    b["Base Color"].default_value, b["Roughness"].default_value = (0.008, 0.014, 0.008, 1), 0.06
    mesh("pool", [(-6000, 60, level), (6000, 60, level), (6000, 9000, level), (-6000, 9000, level)], np.array([[0, 1, 2, 3]]), pool, "far")
    mud = material("mud", [("Ground048", 22, (0.5, 0.55, 0.42), 0.7, None), ("Moss002", 26, (0.5, 0.6, 0.34), 0.7, "up")], 1.0)
    for i in range(46):
        where, away = q.uniform(-0.05, 1.05), 130 + 900 * q.random() ** 1.3
        r = q.uniform(8, 26) * (0.5 + away / 700)
        rock((across(where, away), away, level - r * 0.06), (r, r * 0.5, r * 0.13), mud, i, "far" if away > 420 else "mid", 5, rough=0.35)

    # The dead tree, larger than any house, with lanterns in it.
    far = 620.0
    cx = across(0.29, far)
    for k in range(11):  # its foot
        a = k * 0.571 + 0.2
        p = curve([(cx + 9 * math.cos(a), far + 9 * math.sin(a), level + 34), (cx + 20 * math.cos(a), far + 17 * math.sin(a), level + 11), (cx + (46 + 10 * (k % 3)) * math.cos(a + 0.12), far + 40 * math.sin(a), level - 3)], 40)
        tube(p, np.linspace(8.5, 1.5, 40), bark, "far", 20, 0.30, 8, k, ribs=0.10)
    trunk = curve([(cx, far, level - 4), (cx + 3, far, level + 26), (cx - 5, far, level + 52), (cx + 2, far, level + 74)], 60)
    tube(trunk, np.interp(np.linspace(0, 1, 60), [0, 0.3, 1], [21, 14, 11]), bark, "far", 56, 0.26, 12, 2, ribs=0.16)
    tips = []
    for k, (h, a, up, long, r) in enumerate([(0.98, 0.15, 0.62, 46, 6.5), (0.98, 2.9, 0.55, 50, 7), (0.98, 1.5, 1.0, 40, 6), (0.80, 3.35, 0.26, 44, 5), (0.76, -0.25, 0.22, 46, 5), (0.62, 3.0, 0.10, 32, 3.6), (0.90, 0.9, 0.8, 38, 5)]):
        p = trunk[int(h * 59)]
        tips += branches(p, (math.cos(a), -0.15, up), long, r, bark, "far", 4, 20 + k, 0.40, 14, 0.2, 0.02, (3, 5))
    for i, p in enumerate(tips[:: max(1, len(tips) // 34)]):
        drop = q.uniform(4, 15)
        tube([p, p - [0, 0, drop]], 0.16, dark, "far", 5)
        if i % 3 == 0:
            lathe([(0, 0.9), (0.9, 0.3), (0.9, -0.9), (0, -1.3)], light, p - [0, 2, drop + 1], 8, "far", light="fire")
    hollow = trunk[14]
    boxes([[hollow[0] - 2, far - 14.5, hollow[2] - 4]], [[6, 3, 11]], [0.1], glass, light="fire")

    # A mausoleum, half gone under.
    def chapel(x, y, s, lean, key):
        from mathutils import Matrix, Euler
        M = Matrix.Translation((x, y, level - s * 0.16)) @ Euler(lean).to_matrix().to_4x4()
        put = lambda ob: setattr(ob, "matrix_world", M)
        put(boxes([[0, 0, s * 0.42]], [[s, s * 0.7, s * 0.85]], [0], stone))
        put(boxes([[k * s * 0.52, -s * 0.37, s * 0.42] for k in (-1, -0.42, 0.42, 1)], [[s * 0.10, s * 0.10, s * 0.95]] * 4, [0] * 4, stone))
        roof = [(-0.58, -0.44, 0.85), (0.58, -0.44, 0.85), (0.58, 0.44, 0.85), (-0.58, 0.44, 0.85), (0, -0.44, 1.38), (0, 0.44, 1.38)]
        put(mesh("roof", np.array(roof) * s, [(0, 1, 4), (1, 2, 5, 4), (2, 3, 5), (3, 0, 4, 5), (0, 3, 2, 1)], slate, "far", False))
        for k in (-0.27, 0.0, 0.27):
            t = np.linspace(0, np.pi, 13)
            w = 0.075 if k else 0.11
            h0, h1 = 0.24, 0.52 if k else 0.60
            p = [(k - w, h0), *[(k - w * math.cos(b), h1 + w * 1.7 * math.sin(b) ** 0.8) for b in t], (k + w, h0)]
            put(mesh("pane", [(a * s, -0.357 * s, b_ * s) for a, b_ in p], [tuple(range(len(p)))], glass, "far", False, light="fire"))
            put(boxes([[k * s, -0.37 * s, 0.5 * s], [k * s, -0.37 * s, 0.42 * s]], [[0.012 * s, 0.02 * s, 0.62 * s], [w * 2 * s, 0.02 * s, 0.014 * s]], [0, 0], stone))
        put(boxes([[0, -0.40 * s, 1.52 * s], [0, -0.40 * s, 1.55 * s]], [[0.03 * s, 0.03 * s, 0.30 * s], [0.15 * s, 0.03 * s, 0.03 * s]], [0, 0], stone))
        tower((x + s * 0.75, y + s * 0.2, level - s * 0.2), s * 0.15, s * 1.55, stone, slate, glass, "cone", 8, key=key, lit=0.35, steep=3.4)

    chapel(across(0.70, 520), 520, 34, (0.02, 0.07, -0.18), 1)
    chapel(across(0.93, 760), 760, 34, (0.0, -0.09, 0.15), 2)
    for i in range(24):
        where, away = q.uniform(0.45, 1.05), q.uniform(280, 700)
        s = q.uniform(2.5, 5)
        boxes([[across(where, away), away, level + s * 0.5]], [[s * 0.8, 1, s * 1.7]], [q.normal(0, 0.3)], stone, "far")

    # Dead trees, fainter and fainter.
    for i, (where, away, s) in enumerate([(-0.02, 190, 26), (0.095, 260, 24), (0.50, 330, 22), (0.585, 420, 24), (0.83, 240, 26), (0.99, 180, 28), (0.42, 480, 26), (0.90, 400, 27)]):
        x = across(where, away)
        branches((x, away, level - 2), (q.normal(0, 0.15), 0, 1), s * 0.75, s * 0.052, dark, "mid", 5, 60 + i, 0.42, 12, 0.2, 0.0, (2, 4))
        for k in range(5):
            a = k * 1.256
            tube(curve([(x, away, level + s * 0.10), (x + s * 0.10 * math.cos(a), away + s * 0.1 * math.sin(a), level + 1), (x + s * 0.26 * math.cos(a), away + s * 0.2 * math.sin(a), level - 1.5)], 14), s * 0.028, dark, "mid", 8, 0.2, 1, k)
    for i in range(26):
        where, away, s = q.uniform(-0.1, 1.1), q.uniform(620, 1500), q.uniform(40, 80)
        branches((across(where, away), away, level - 2), (q.normal(0, 0.2), 0, 1), s * 0.7, s * 0.05, dark, "far", 3, 100 + i, 0.40, 8, 0.1, 0.0, (3, 5))

    sky("EveningSkyHDRI045B", 180, 1.1, (0.74, 0.80, 0.72))
    sun((-0.55, 0.45, 0.50), 2.2, (0.72, 0.95, 0.72), 2.0)
