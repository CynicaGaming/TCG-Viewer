"""Draws the five land tables and writes them to data/scenes. Needs numpy, scipy and OpenCV.

    python make_scenes.py [name ...]

Each one is calm, dark ground in the middle, where the cards are, with scenery around it. There are
three pictures for each, which src/scenery.glsl lights and moves:

- name.jpg: the colors, with soft daylight already on them
- name-relief.jpg: the direction each point faces (red, green) and its height (blue)
- name-traits.jpg: how rough it is (red), what flows, such as water and lava (green), and what sways
  in the wind or glows (blue)
"""
import sys
from pathlib import Path

import cv2
import numpy as np
from scipy.spatial import cKDTree

W, H = 2560, 1440
OUT = Path(__file__).parent.parent / "data/scenes"
Y, X = np.mgrid[0:H, 0:W].astype(np.float32)
rng = np.random.default_rng(1)


def noise(size, octaves=5, stretch=(1, 1), rough=0.5):
    """Smooth random hills, `size` pixels across at the largest, about -1 to 1."""
    total, weight = np.zeros((H, W), np.float32), 1.0
    for i in range(octaves):
        cell = size / 2**i
        if cell < 1.5:
            break
        shape = (int(H / cell / stretch[1]) + 4, int(W / cell / stretch[0]) + 4)
        grid = rng.standard_normal(shape).astype(np.float32)
        across = X / cell / stretch[0] + 1 + rng.random()
        down = Y / cell / stretch[1] + 1 + rng.random()
        total += weight * cv2.remap(grid, across, down, cv2.INTER_CUBIC, borderMode=cv2.BORDER_REFLECT)
        weight *= rough
    return total / (total.std() * 2)


def ridges(size, octaves=6):
    """Sharp crests, 0 to 1."""
    total, weight, sum_ = 0, 1.0, 0
    for i in range(octaves):
        if size / 2**i < 3:
            break
        total = total + weight * (1 - np.abs(np.clip(noise(size / 2**i, 1), -1, 1))) ** 2
        sum_ += weight
        weight *= 0.5
    return total / sum_


def bend(image, amount, size):
    """Pushes a picture around, for flowing and broken shapes."""
    return cv2.remap(image, X + amount * noise(size, 4), Y + amount * noise(size, 4), cv2.INTER_LINEAR, borderMode=cv2.BORDER_REFLECT)


def blur(image, size):
    small = 1 if size < 8 else int(size // 4)
    if small == 1:
        return cv2.GaussianBlur(image, (0, 0), size)
    low = cv2.resize(image, (W // small, H // small), interpolation=cv2.INTER_AREA)
    return cv2.resize(cv2.GaussianBlur(low, (0, 0), size / small), (W, H), interpolation=cv2.INTER_CUBIC)


def step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return a + (b - a) * t[..., None]


def rgb(*color):
    return np.array(color, np.float32) / 255


def ramp(value, *stops):
    """A color for each value, between (value, color) stops."""
    at = [stop[0] for stop in stops]
    return np.stack([np.interp(value, at, [stop[1][i] / 255 for stop in stops]) for i in range(3)], -1).astype(np.float32)


SUN = np.array([-0.52, -0.6, 0.61], np.float32)


def sunlight(height, steep=1.0):
    """How directly the sun, at the top left, falls on each point: 1 on level ground."""
    down, across = np.gradient(height * steep)
    return np.clip((-across * SUN[0] - down * SUN[1] + SUN[2]) / np.sqrt(across**2 + down**2 + 1), 0, None) / SUN[2]


def shadow(height, reach=60, slope=0.9):
    """1 in the sun, 0 where something higher is in the way."""
    over = np.zeros_like(height)
    for i in range(2, reach, 2):
        moved = cv2.warpAffine(height, np.float32([[1, 0, i * 0.66], [0, 1, i * 0.75]]), (W, H), borderMode=cv2.BORDER_REPLICATE)
        over = np.maximum(over, moved - height - i * slope)
    return 1 - blur(np.clip(over / 6, 0, 1), 1.5)


def hollows(height, size):
    """Darker in dips and at the foot of things."""
    return np.clip(1 + (height - blur(height, size)) / size * 1.2, 0.25, 1.25)


def plates(across, down, rough=16):
    """Broken slabs of stone: the distance to the nearest crack, and a tone for each slab."""
    seeds = np.array([((c + (r % 2) / 2 + rng.uniform(-0.34, 0.34)) * across, (r + rng.uniform(-0.34, 0.34)) * down)
                      for r in range(-1, int(H / down) + 2) for c in range(-1, int(W / across) + 2)])
    points = np.stack([X + rough * noise(150, 6, rough=0.62), Y + rough * noise(150, 6, rough=0.62)], -1)
    near, slab = cKDTree(seeds).query(points.reshape(-1, 2), k=2, workers=-1)
    gap = (near[:, 1] - near[:, 0]).reshape(H, W).astype(np.float32)
    return gap, rng.uniform(-1, 1, len(seeds)).astype(np.float32)[slab[:, 0]].reshape(H, W)


def border(start=0.8, wander=0.12):
    """Below 0 on the ground in the middle, rising above 0 toward the sides and corners."""
    across, down = np.abs(X / W * 2 - 1), np.abs(Y / H * 2 - 1)
    return across + 0.10 * down**3 * step(0.35, 0.9, across) + wander * noise(420, 5) * 0.55 - start


def ground(color, across=300, down=230, rough=16, crack=16, bumps=1.0):
    """The stone in the middle: its color, height and distance to a crack."""
    gap, tone = plates(across, down, rough)
    small, _ = plates(across / 3.2, down / 3.2, rough * 0.7)
    chips = step(0, 5, small + 40 * step(-0.1, 0.5, noise(260, 3)))  # finer cracks here and there
    height = 9 * np.clip(gap / crack, 0, 1) ** 0.55 + 1.6 * chips
    height += bumps * (2.2 * noise(70, 6, rough=0.6) + 0.8 * noise(7, 3))
    lit = sunlight(height, 0.55) * hollows(height, 14) * (0.35 + 0.65 * step(-2, crack * 0.8, gap))
    stain = 1 + 0.10 * tone + 0.13 * noise(330, 4) + 0.05 * noise(24, 4)
    return color * (lit * stain)[..., None], height, gap


def facing(height, steep=0.6):
    """Which way each point leans: across and down, from -1 to 1."""
    down, across = np.gradient(blur(height, 0.8) * steep)
    size = np.sqrt(across**2 + down**2 + 1)
    return np.stack([-across / size, -down / size], -1).astype(np.float32)


class Scene:
    """The pictures of a scene while it is being made. Everything but the color is one number."""

    def __init__(self, color, height, depth, rough):
        self.color, self.facing = color, facing(height)
        self.depth, self.rough = [np.full((H, W), part, np.float32) if np.isscalar(part) else part for part in (depth, rough)]
        self.flow, self.sway = np.zeros((H, W), np.float32), np.zeros((H, W), np.float32)

    def cover(self, mask, color, facing_, depth, rough, sway=0.0):
        """Lays something over it where the mask is."""
        self.color = mix(self.color, color, mask)
        self.facing = mix(self.facing, facing_, mask)
        for name, value in (("depth", depth), ("rough", rough), ("sway", sway)):
            setattr(self, name, getattr(self, name) * (1 - mask) + value * mask)

    def save(self, name, middle=0.95, edge=0.8):
        far = np.hypot((X / W - 0.5) * 1.05, (Y / H - 0.5) * 1.15) / 0.75
        color = np.clip(self.color * (middle + (edge - middle) * step(0.45, 1.05, far))[..., None], 0, None)
        color = np.where(color > 0.7, 0.7 + 0.3 * np.tanh((color - 0.7) / 0.3), color)  # no hard white
        color += rng.normal(0, 0.004, (H, W, 1)).astype(np.float32)
        relief = np.dstack([self.facing * 0.5 + 0.5, self.depth])
        traits = cv2.resize(np.dstack([self.rough, self.flow, self.sway]), (W // 2, H // 2), interpolation=cv2.INTER_AREA)
        OUT.mkdir(exist_ok=True)
        size = 0
        for end, image, quality in (("", color, 86), ("-relief", relief, 78), ("-traits", traits, 88)):
            image = (np.clip(image, 0, 1) * 255).astype(np.uint8)[..., ::-1]
            whole = cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444 if end else cv2.IMWRITE_JPEG_SAMPLING_FACTOR_420
            file = OUT / f"{name}{end}.jpg"
            cv2.imwrite(str(file), image, [cv2.IMWRITE_JPEG_QUALITY, quality, cv2.IMWRITE_JPEG_SAMPLING_FACTOR, whole])
            size += file.stat().st_size
        print(name, size // 1024, "KB")


def mountain():
    global rng
    rng = np.random.default_rng(11)
    out = border(0.80, 0.13)
    stone, height, gap = ground(rgb(74, 66, 64), 330, 250, 20, 15, 1.2)
    scene = Scene(stone, height, 0.34 + 0.012 * np.clip(height, -4, 12), 0.72)

    # Crags at the sides, with lava filling the low parts.
    rocks = bend(ridges(230), 26, 120)
    land = 150 * (rocks - 0.45) + 26 * noise(60, 5, rough=0.6) - 34 * step(0.03, 0.26, out)
    land = land * step(-0.02, 0.09, out)
    depth = -land - 6 + 30 * (step(0.01, 0.12, out) - 1)
    molten = step(-3, 5, depth) * step(0.0, 0.04, out)
    crags = np.maximum(land, -6)
    crag = rgb(76, 64, 60) * (sunlight(crags, 0.5) * hollows(crags, 26) * (0.35 + 0.65 * shadow(crags, 70)))[..., None]
    crag *= (1 + 0.2 * noise(16, 4))[..., None]
    side = step(0.0, 0.07, out)
    scene.cover(side, crag, facing(crags, 0.5), np.clip(0.36 + crags / 130, 0, 1), 0.62)

    # Lava flows along bent streaks, with cooling crust drifting on it.
    flow = bend(noise(170, 6, (1, 2.6), 0.58), 60, 260)
    crust_gap, _ = plates(74, 88, 26)
    crust = step(-0.35, 0.3, flow) * step(5, 17, crust_gap)
    heat = np.clip(0.42 - 0.34 * flow + 0.16 * step(2, 26, depth) + 0.05 * noise(9, 3), 0, 1)
    lava = ramp(heat, (0, (60, 8, 4)), (0.25, (150, 22, 6)), (0.5, (232, 74, 12)), (0.72, (255, 140, 30)), (0.92, (255, 206, 92)), (1, (255, 236, 160)))
    skin = 5 * step(3, 20, crust_gap) * crust + 1.2 * noise(12, 3)
    lava = mix(lava, rgb(44, 20, 16) * (1 + 0.4 * noise(12, 3))[..., None], 0.88 * crust)
    scene.cover(molten, lava, facing(skin, 0.6), 0.1, 0.35 + 0.35 * crust)
    scene.flow = molten
    # Cracks near the sides glow, less and less toward the middle.
    reach = step(-0.40, 0.02, out) * step(-0.25, 0.6, noise(240, 4) + 1.3 * step(-0.2, 0.03, out))
    scene.sway = np.exp(-((gap / 5.5) ** 2)) * reach * (1 - side)
    warm = blur(scene.flow, 60) * (1 - molten)
    scene.color += rgb(255, 84, 18) * (0.25 * warm)[..., None]
    scene.save("mountain")


def island():
    global rng
    rng = np.random.default_rng(23)
    out = border(0.76, 0.12)
    stone, height, gap = ground(rgb(66, 82, 92), 320, 250, 18, 15, 0.9)
    scene = Scene(stone, height, 0.40 + 0.012 * np.clip(height, -4, 12), 0.48)
    # Sand lies between the last stones and the water, and blows into the cracks.
    dunes = 5 * noise(130, 4) + 2.2 * np.sin((X * 0.5 + Y + 46 * noise(210, 3)) / 7.5) * step(-0.3, 0.8, noise(180, 3)) + 0.7 * noise(5, 2)
    wet = step(0.03, 0.09, out)
    sand = mix(np.broadcast_to(rgb(146, 128, 98), stone.shape), np.broadcast_to(rgb(88, 78, 64), stone.shape), wet)
    sand = sand * (sunlight(dunes, 0.42) * (0.9 + 0.1 * noise(3, 2)))[..., None]
    edge = out + 0.03 * noise(60, 4) + 0.05 * np.exp(-((gap / 12) ** 2))
    cover = step(-0.055, -0.02, edge + 0.0035 * (9 - np.clip(height, 0, 12)))
    fall = np.clip(1 - 0.5 * blur(1 - cover, 9) * cover, 0, 1)
    scene.cover(cover, sand * fall[..., None], facing(dunes * (1 - 0.6 * wet), 0.42), 0.36 - 0.2 * wet, 0.88 - 0.6 * wet)

    # The shader adds the waves, the foam and the light on the bottom.
    deep = np.clip((out - 0.10) / 0.24, 0, 1.3) + 0.05 * noise(200, 4)
    water = ramp(np.clip(deep, 0, 1), (0, (112, 172, 162)), (0.12, (58, 154, 160)), (0.35, (22, 112, 142)), (0.65, (12, 72, 116)), (1, (8, 42, 82)))
    sea = step(0.085, 0.11, out) * np.clip(0.4 + deep * 5, 0, 1)
    scene.cover(sea, water, np.zeros((H, W, 2), np.float32), 0.08, 0.08)
    scene.flow = np.clip((out - 0.04) / 0.4, 0, 1)
    scene.save("island")


def scatter(chance, count):
    """`count` random places, more of them where `chance` is higher."""
    small = np.clip(cv2.resize(chance, (W // 4, H // 4)), 0, None).ravel()
    chosen = rng.choice(small.size, count, p=small / small.sum())
    return np.stack([chosen % (W // 4), chosen // (W // 4)], -1) * 4 + rng.uniform(0, 4, (count, 2))


def paint(color):
    return tuple(int(part) for part in np.clip(np.asarray(color) * 255, 0, 255))


class Layer:
    """Shapes drawn together, which then throw one shadow on everything under them."""

    def __init__(self):
        # OpenCV only smooths edges in pictures of whole numbers.
        self.color, self.mask = np.zeros((H, W, 3), np.uint8), np.zeros((H, W), np.uint8)
        self.facing, self.bend = np.zeros((H, W, 3), np.uint8), np.zeros((H, W), np.uint8)

    def shape(self, points, color, facing_=(0, 0), sway=1.0):
        points = np.round(np.asarray(points) * 16).astype(np.int32)
        lean = (facing_[0] * 0.5 + 0.5, facing_[1] * 0.5 + 0.5, 0)
        for image, value in ((self.color, paint(color)), (self.mask, 255), (self.facing, paint(lean)), (self.bend, int(255 * sway))):
            cv2.fillPoly(image, [points], value, cv2.LINE_AA, 4)

    def dot(self, x, y, size, color):
        for image, value in ((self.color, paint(color)), (self.mask, 255), (self.facing, (128, 128, 0))):
            cv2.circle(image, (int(x * 16), int(y * 16)), int(size * 16), value, -1, cv2.LINE_AA, 4)

    def over(self, scene, drop, dark, depth, rough):
        mask = self.mask.astype(np.float32) / 255
        whole = np.maximum(mask, 1 / 255)[..., None]  # the edge pixels are already mixed with black
        cast = cv2.warpAffine(mask, np.float32([[1, 0, drop * 0.7], [0, 1, drop]]), (W, H))
        scene.color = scene.color * (1 - dark * blur(cast, drop * 0.7))[..., None]
        lean = np.clip(self.facing[..., :2].astype(np.float32) / 255 / whole, 0, 1) * 2 - 1
        scene.cover(mask, np.clip(self.color.astype(np.float32) / 255 / whole, 0, 2), lean, depth, rough, self.bend.astype(np.float32) / 255 / whole[..., 0])


def leaf(layer, x, y, angle, length, wide, color, sway=1.0):
    """Two halves, one of them lit, along a bent middle."""
    t = np.linspace(0, 1, 9)
    along = np.array([np.cos(angle), np.sin(angle)])
    aside = np.array([-along[1], along[0]])
    curve = rng.uniform(-0.18, 0.18) * length
    middle = np.array([x, y]) + np.outer(t * length, along) + np.outer(np.sin(t * np.pi) * curve, aside)
    reach = np.outer(np.sin(np.pi * t**0.72) * wide * length, aside)
    sunny = 1 if aside @ SUN[:2] > 0 else -1
    layer.shape(np.concatenate([middle, (middle + sunny * reach)[::-1]]), color * 1.08, sunny * aside * 0.42, sway)
    layer.shape(np.concatenate([middle, (middle - sunny * reach)[::-1]]), color * 0.88, -sunny * aside * 0.42, sway)
    vein = np.concatenate([middle, (middle + aside * max(1.0, length * 0.018))[::-1]])
    layer.shape(vein, color * 1.45, (0, 0), sway)


def fern(layer, x, y, angle, length, color):
    count = int(length / 7)
    turn = rng.uniform(-0.9, 0.9) / count
    place = np.array([x, y], float)
    for i in range(count):
        angle += turn
        place = place + 7 * np.array([np.cos(angle), np.sin(angle)])
        size = length * 0.30 * np.sin(np.pi * (0.12 + 0.88 * i / count)) + 4
        for side in (-1, 1):
            leaf(layer, *place, angle + side * 1.12, size, 0.13, color * rng.uniform(0.85, 1.15))


def moss(scene, gap, amount, color):
    """Grows in the cracks and spreads over the stone in patches."""
    tufts = 3.4 * noise(9, 2) + 2.4 * noise(26, 3)
    grown = step(0.0, 0.5, amount + 0.75 * np.exp(-((gap / 13) ** 2)) + 0.5 * noise(110, 5, rough=0.65) + 0.05 * tufts - 0.45)
    green = color * (sunlight(tufts, 0.75) * (0.85 + 0.25 * noise(60, 4)))[..., None]
    scene.cover(grown, green, facing(tufts, 0.6), scene.depth + 0.05, 0.95)


def forest():
    global rng
    rng = np.random.default_rng(37)
    out = border(0.82, 0.13)
    stone, height, gap = ground(rgb(70, 78, 68), 290, 230, 20, 17, 1.0)
    scene = Scene(stone, height, 0.30 + 0.012 * np.clip(height, -4, 12), 0.74)
    moss(scene, gap, 0.62 * step(-0.55, 0.0, out), rgb(66, 92, 38))
    scene.color *= (1 - 0.75 * step(-0.05, 0.08, out))[..., None]
    low, high = rgb(24, 54, 30), rgb(94, 136, 50)
    for i, (count, size, start) in enumerate(((1150, 104, -0.015), (1000, 94, 0.015), (850, 84, 0.05), (600, 76, 0.09))):
        layer = Layer()
        for j, (x, y) in enumerate(scatter(step(start, start + 0.05, out + 0.04 * noise(90, 3)), count)):
            color = low + (high - low) * np.clip(i / 3 * 0.8 + rng.uniform(-0.12, 0.2), 0, 1)
            color = color * rng.uniform(0.8, 1.15) * np.array([rng.uniform(0.85, 1.25), 1, rng.uniform(0.8, 1.1)])
            angle = rng.uniform(0, 2 * np.pi)
            if j % 9 == 0:
                fern(layer, x, y, angle, size * rng.uniform(1.4, 2.2), color)
            else:
                leaf(layer, x, y, angle, size * rng.uniform(0.55, 1.1), rng.uniform(0.17, 0.27), color, 0.4 + 0.2 * i)
        layer.over(scene, 11, 0.62, 0.5 + 0.15 * i, 0.42)
    fallen = Layer()
    for x, y in scatter(step(-0.4, -0.02, out) * (1 - step(0, 0.05, out)), 46):
        leaf(fallen, x, y, rng.uniform(0, 6.3), rng.uniform(24, 46), 0.24, rgb(142, 112, 44) * rng.uniform(0.5, 0.95), 0.0)
    fallen.over(scene, 5, 0.5, 0.46, 0.6)
    scene.save("forest", 0.95, 0.72)


def root(height, x, y, angle, thick, length):
    """Raises a winding, thinning tube out of the height, with smaller ones branching off."""
    for i in range(length):
        left = 1 - i / length
        r = max(thick * left**0.8, 1.5)
        x, y = x + np.cos(angle) * 3, y + np.sin(angle) * 3
        angle += rng.normal(0, 0.075)
        a, b, c, d = int(max(y - r, 0)), int(min(y + r + 1, H)), int(max(x - r, 0)), int(min(x + r + 1, W))
        if a >= b or c >= d:
            continue
        round_ = np.clip(r * r - (X[a:b, c:d] - x) ** 2 - (Y[a:b, c:d] - y) ** 2, 0, None)
        np.maximum(height[a:b, c:d], np.sqrt(round_), out=height[a:b, c:d])
        if thick > 7 and rng.random() < 0.014:
            root(height, x, y, angle + rng.choice([-1, 1]) * rng.uniform(0.4, 1.0), r * 0.6, int(length * left * 0.7))


def swamp():
    global rng
    rng = np.random.default_rng(41)
    out = border(0.79, 0.14)
    mud, height, gap = ground(rgb(66, 60, 70), 270, 215, 22, 19, 1.1)
    scene = Scene(mud, height, 0.36 + 0.012 * np.clip(height, -4, 12), 0.5 + 0.12 * noise(170, 4))
    moss(scene, gap, 0.42 * step(-0.5, 0.0, out) - 0.12, rgb(66, 74, 44))

    # Still, black water. The shader adds what it reflects, the mist and the lights.
    water = rgb(20, 34, 32) * (1 + 0.5 * noise(240, 4))[..., None]
    shore = out + 0.035 * noise(60, 4)
    scene.color *= (1 - 0.55 * step(-0.09, 0.0, shore))[..., None]
    pool = step(-0.004, 0.012, shore)
    scene.cover(pool, water, np.zeros((H, W, 2), np.float32), 0.12, 0.08)
    scene.flow = pool.copy()

    # Duckweed drifts together at the banks.
    weed = Layer()
    drift = np.clip(noise(150, 5, rough=0.62) + 0.7 * np.exp(-(((out - 0.04) / 0.05) ** 2)) - 0.45, 0, 1) * pool
    for x, y in scatter(drift**0.6, 17000):
        weed.dot(x, y, rng.uniform(1.8, 4.6), rgb(92, 112, 44) * rng.uniform(0.55, 1.15))
    weed.over(scene, 3, 0.4, 0.15, 0.6)
    pads = Layer()
    for x, y in scatter(step(0.02, 0.07, out), 64):
        size, turn = rng.uniform(17, 38), rng.uniform(0, 6.3)
        around = turn + np.linspace(0.22, 2 * np.pi - 0.22, 26)
        rim = np.array([x, y]) + size * np.stack([np.cos(around), np.sin(around) * 0.92], -1)
        color = rgb(66, 92, 50) * rng.uniform(0.7, 1.15)
        pads.shape(np.concatenate([[[x, y]], rim]), color * 0.72, sway=0.5)
        pads.shape(np.concatenate([[[x, y]], np.array([x, y]) + (rim - [x, y]) * 0.9]), color, sway=0.5)
        for spoke in rim[::4]:
            aside = (spoke - [x, y])[::-1] * [-0.02, 0.02]
            pads.shape([[x, y], spoke * 0.9 + np.array([x, y]) * 0.1 + aside, spoke * 0.9 + np.array([x, y]) * 0.1 - aside], color * 1.25, sway=0.5)
    pads.over(scene, 6, 0.6, 0.2, 0.3)
    afloat = np.maximum(weed.mask, pads.mask).astype(np.float32) / 255

    # Roots reach in from the sides.
    wood = np.zeros((H, W), np.float32)
    for _ in range(26):
        right = rng.random() < 0.5
        root(wood, W + 10 if right else -10, rng.uniform(-60, H + 60), (np.pi if right else 0) + rng.normal(0, 0.55), rng.uniform(13, 30), int(rng.uniform(60, 128)))
    there = step(0.5, 2.5, wood)
    bark = wood * 0.8 + 1.5 * bend(noise(7, 2, (3, 1)), 8, 60) * there
    timber = rgb(82, 72, 66) * (sunlight(bark, 0.55) * (0.95 + 0.16 * noise(40, 4)))[..., None]
    timber = mix(timber, rgb(72, 84, 42) * sunlight(bark + noise(6, 2), 0.7)[..., None], step(0.1, 0.7, noise(90, 4)) * 0.8)
    cast = cv2.warpAffine(there, np.float32([[1, 0, 12], [0, 1, 17]]), (W, H))
    scene.color *= (1 - 0.6 * blur(cast, 10))[..., None]
    scene.cover(there, timber, facing(bark, 0.55), 0.35 + np.clip(wood / 45, 0, 0.6), 0.55)
    scene.flow *= (1 - there) * (1 - afloat)
    scene.save("swamp")


def plains():
    global rng
    rng = np.random.default_rng(53)
    out = border(0.82, 0.12)
    stone, height, gap = ground(rgb(112, 98, 76), 310, 215, 13, 15, 0.9)
    soil = rgb(66, 54, 32) * (1 + 0.3 * noise(14, 3))[..., None]
    scene = Scene(stone * 0.84, height, 0.30 + 0.012 * np.clip(height, -4, 12), 0.8)
    scene.cover(step(0.0, 0.05, out + 0.015 * noise(50, 3)), soil, np.zeros((H, W, 2), np.float32), 0.25, 0.95)
    wind = -1.05 + 0.75 * noise(430, 3)
    gust = noise(260, 4)

    def blades(count, chance, length, light, green, sway):
        layer = Layer()
        places = scatter(chance, count)
        for x, y in places[np.argsort(places[:, 1])]:
            px, py = min(int(x), W - 1), min(int(y), H - 1)
            angle = wind[py, px] + rng.normal(0, 0.3)
            size = length * rng.uniform(0.6, 1.25)
            tone = np.clip(light + 0.2 * gust[py, px] + rng.uniform(-0.18, 0.18), 0, 1)
            color = rgb(92, 78, 34) + (rgb(222, 184, 92) - rgb(92, 78, 34)) * tone
            if rng.random() < green:
                color = rgb(66, 84, 34) + (rgb(140, 152, 66) - rgb(66, 84, 34)) * tone
            way = np.array([np.cos(angle), np.sin(angle)])
            aside = np.array([-way[1], way[0]]) * rng.uniform(1.6, 3.2)
            bow = np.array([-way[1], way[0]]) * size * rng.uniform(-0.22, 0.22)
            foot = np.array([x, y])
            sides = aside / np.hypot(*aside) * rng.choice([-0.5, 0.5])
            layer.shape([foot - aside, foot + way * size * 0.55 + bow - aside * 0.7, foot + way * size, foot + way * size * 0.55 + bow + aside * 0.7, foot + aside], color, sides, sway)
            if rng.random() < 0.10 * (1 - green):  # an ear of grain
                for k in range(6):
                    seat = foot + way * size * (0.82 + 0.05 * k)
                    for side in (-1, 1):
                        grain = angle + side * 0.5
                        leaf(layer, *seat, grain, 9, 0.24, color * 1.06, sway)
        return layer

    seams = np.exp(-((gap / 8) ** 2)) * step(-0.25, 0.7, noise(200, 4) + 0.8 * step(-0.4, 0, out))
    blades(2600, seams * (1 - step(-0.05, 0.03, out)), 17, 0.3, 0.75, 0.12).over(scene, 4, 0.5, 0.42, 0.7)
    rows = ((6000, -0.02, 58, 0.12, 0.35), (6000, 0.005, 66, 0.36, 0.22), (5400, 0.035, 70, 0.58, 0.14), (3700, 0.07, 70, 0.74, 0.08))
    for i, (count, start, length, light, green) in enumerate(rows):
        chance = step(start, start + 0.05, out + 0.04 * noise(70, 3))
        blades(count, chance, length, light, green, 0.4 + 0.2 * i).over(scene, 7, 0.5, 0.45 + 0.15 * i, 0.6)
    flowers = Layer()
    for x, y in scatter(step(-0.01, 0.05, out) * step(0.2, 0.9, noise(170, 3)), 110):
        size, color = rng.uniform(5, 9), [rgb(236, 230, 212), rgb(206, 84, 52), rgb(236, 200, 88)][rng.integers(3)] * 0.92
        for petal in range(6):
            leaf(flowers, x, y, petal * np.pi / 3 + rng.normal(0, 0.1), size, 0.32, color)
        flowers.dot(x, y, 1.8, rgb(128, 92, 26))
    flowers.over(scene, 4, 0.5, 0.95, 0.6)
    scene.color *= (0.92 + 0.10 * gust * step(0, 0.1, out))[..., None]
    scene.save("plains", 0.95, 0.8)


SCENES = [plains, island, swamp, mountain, forest]

if __name__ == "__main__":
    for scene in SCENES:
        if len(sys.argv) < 2 or scene.__name__ in sys.argv[1:]:
            scene()
