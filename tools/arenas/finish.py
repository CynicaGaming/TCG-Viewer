"""Turns renders into the pictures the app loads."""
from kit import *
import OpenEXR
import pyoidn


class Passes:
    """The passes of a render. All of them together don't fit in memory, so they are kept apart on the
    disk until they are asked for."""

    def __init__(self, file):
        self.folder = file.with_suffix("")
        self.folder.mkdir(exist_ok=True)
        order = {"R": 0, "G": 1, "B": 2, "A": 3, "X": 0, "Y": 1, "Z": 2, "V": 0}
        for part in OpenEXR.File(str(file), separate_channels=True).parts:
            names = sorted(part.channels, key=lambda name: order.get(name[-1], 9))
            whole = np.stack([part.channels[name].pixels for name in names], -1).astype(np.float32)
            self.shape = whole.shape[:2]
            np.save(self.folder / names[0].rpartition(".")[0].split(".", 1)[-1], whole)

    def __getitem__(self, key):
        return np.load(self.folder / f"{key}.npy")


def clean(p, key):
    c = np.ascontiguousarray(p[key][..., :3])
    if not c.any():
        return c
    a, n = (np.ascontiguousarray(p[k][..., :3]) for k in ("Denoising Albedo", "Denoising Normal"))
    return np.maximum(pyoidn.denoise(c, albedo=np.clip(a, 0, 1), normal=n, hdr=True), 0)


# The picture files. "color" goes from 0 to 1.6 and "fire" to 6, as gamma 2.2.
DAY, FIRE = 1.6, 6.0


def luma(c):
    return c @ np.array([0.2126, 0.7152, 0.0722], np.float32)


def bleed(c, a):
    """Carries color past the edges of what is there, so that no dark line shows around it."""
    out, weight = c * a[..., None], a.copy()
    total, sum_ = out.copy(), weight.copy()
    for s in (2, 6, 18, 60):
        small = (max(1, c.shape[1] // max(1, s // 2)), max(1, c.shape[0] // max(1, s // 2)))
        w = cv2.GaussianBlur(cv2.resize(a, small, interpolation=cv2.INTER_AREA), (0, 0), 2)
        o = cv2.GaussianBlur(cv2.resize(out, small, interpolation=cv2.INTER_AREA), (0, 0), 2)
        k = 10.0 ** (-2 * [2, 6, 18, 60].index(s) - 2)
        total += k * cv2.resize(o, a.shape[::-1])
        sum_ += k * cv2.resize(w, a.shape[::-1])
    return total / np.maximum(sum_[..., None], 1e-12)


def paint(c, size=3.0, edges=0.55):
    """Goes over a picture with brushstrokes along its shapes, smaller where there is detail."""
    g = np.clip(c / DAY, 0, 1) ** (1 / 2.2)
    g = np.ascontiguousarray(g.astype(np.float32))
    l = cv2.GaussianBlur(luma(g), (0, 0), 1.0)
    gx, gy = cv2.Sobel(l, cv2.CV_32F, 1, 0), cv2.Sobel(l, cv2.CV_32F, 0, 1)
    E, F, G = (cv2.GaussianBlur(v, (0, 0), size * 1.3) for v in (gx * gx, gx * gy, gy * gy))
    root = np.sqrt((E - G) ** 2 + 4 * F * F)
    angle = 0.5 * np.arctan2(2 * F, E - G) + np.pi / 2
    flow = np.dstack([np.cos(angle), np.sin(angle), np.clip(root / (E + G + 1e-6), 0, 1)]).astype(np.float32)
    busy = np.sqrt(E + G)
    radius = (size * (1.35 - 0.8 * step(0.02, 0.35, busy))).astype(np.float32)
    out = np.empty_like(g)
    f = ctypes.POINTER(ctypes.c_float)
    FAST.strokes(*(v.ctypes.data_as(f) for v in (g, np.ascontiguousarray(flow), np.ascontiguousarray(radius), out)), g.shape[1], g.shape[0])
    # Pigment gathers along the strokes, and the darkest and lightest edges are drawn again.
    noise = rng.standard_normal(l.shape).astype(np.float32)
    grain = np.zeros_like(l)
    yy, xx = np.mgrid[0:l.shape[0], 0:l.shape[1]].astype(np.float32)
    for i in range(-5, 6):
        grain += cv2.remap(noise, xx + i * 1.5 * flow[..., 0], yy + i * 1.5 * flow[..., 1], cv2.INTER_LINEAR, borderMode=cv2.BORDER_REFLECT)
    grain = cv2.GaussianBlur(grain, (0, 0), 0.8)
    out = out * (1 + 0.028 * grain / grain.std())[..., None]
    detail = g - cv2.GaussianBlur(g, (0, 0), size * 0.8)
    out = out + edges * detail
    return (np.clip(out, 0, 1) ** 2.2 * DAY).astype(np.float32)


def grade(c, g):
    """The land's own colors: a tint for its shadows and one for its lights, and how strong color is."""
    l = luma(c)[..., None]
    t = step(0.0, 0.45, l)
    c = c * (np.array(g["dark"]) * (1 - t) + np.array(g["light"]) * t) * g.get("gain", 1)
    l = luma(c)[..., None]
    return np.maximum(l + (c - l) * g.get("rich", 1.15), 0).astype(np.float32)


def code(c, most):
    return (np.clip(c / most, 0, 1) ** (1 / 2.2) * 255 + 0.5).astype(np.uint8)


def write(folder, name, image, quality=88):
    folder.mkdir(parents=True, exist_ok=True)
    file = folder / name
    if name.endswith(".jpg"):  # numbers, whose three channels have nothing to do with each other
        cv2.imwrite(str(file), image[..., ::-1], [cv2.IMWRITE_JPEG_QUALITY, quality, cv2.IMWRITE_JPEG_SAMPLING_FACTOR, cv2.IMWRITE_JPEG_SAMPLING_FACTOR_444])
    else:
        from PIL import Image
        Image.fromarray(image).save(file, quality=quality, method=5, alpha_quality=90, exact=True)
    print(name, image.shape, file.stat().st_size // 1024, "KB")


def half(v, size=None):
    return cv2.resize(v, size or (v.shape[1] // 2, v.shape[0] // 2), interpolation=cv2.INTER_AREA)


def finish_world(name, look, scale, folder):
    """Writes the sky and the far and near parts of the world, with the air between them."""
    src = ART / "render"
    size = 1.8 * scale  # of the brush
    p = Passes(src / f"{name}-sky.exr")
    sky_ = grade(p["Combined"][..., :3] * look.get("sky", 1), look)
    write(folder, "sky.webp", code(half(paint(sky_, size)), DAY), 90)
    fires = 0
    for layer in ("mid", "far"):
        p = Passes(src / f"{name}-{layer}.exr")
        a = np.clip(p["Combined"][..., 3], 0, 1)
        day = clean(p, "Combined_sky") + clean(p, "Combined_sun")
        fire = clean(p, "Combined_fire")
        deep = np.linalg.norm(p["Position"], axis=-1) / np.maximum(a, 1e-3)
        up = p["Position"][..., 2] / np.maximum(a, 1e-3)
        thick = 1 - np.exp(-(deep / look["air"]) * (0.35 + 0.65 * step(look.get("top", 160), -60, up)))
        day = grade(bleed(day / np.maximum(a, 1e-3)[..., None], a) * look.get("world", 1), look)
        day = day * (1 - thick[..., None]) + np.array(look["haze"], np.float32) * thick[..., None]
        write(folder, f"{layer}.webp", np.dstack([code(paint(day, size * 0.8), DAY), (a * 255).astype(np.uint8)]))
        fire = fire * (1 - 0.6 * thick[..., None])
        fires = fire if layer == "mid" else fires + fire * (1 - before[..., None])
        before = a
    write(folder, "world-fire.webp", code(fires, FIRE), 88)


def finish(name, g, look, scale, folder):
    """Writes the pictures of the stage of a land. `g` holds what its ground() made."""
    src = ART / "render"
    size = 3.0 * scale  # of the brush

    def shares(p):
        sky_, sun_ = clean(p, "Combined_sky"), clean(p, "Combined_sun")
        a = np.clip(p["Combined"][..., 3], 0, 1)
        return sky_ + sun_, luma(sun_) / np.maximum(luma(sky_ + sun_), 1e-5), clean(p, "Combined_fire"), a

    p = Passes(src / f"{name}-ground.exr")
    day, sunny, fire, a = shares(p)
    solid = np.maximum(a, 1e-3)[..., None]
    at = p["Position"] / solid
    # Numbers made on the ground's own grid, seen from the eye.
    x0, y0, fine = g["X"][0, 0], g["Y"][0, 0], g["X"][0, 1] - g["X"][0, 0]
    mx, my = ((at[..., 0] - x0) / fine).astype(np.float32), ((at[..., 1] - y0) / fine).astype(np.float32)
    # Softened, because a mask that ends within a pixel shows as dots.
    seen = lambda v: cv2.GaussianBlur(cv2.remap(np.asarray(v, np.float32), mx, my, cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE), (0, 0), 2.2 * scale)
    day = grade(bleed(day / solid, a), look)
    write(folder, "ground.webp", np.dstack([code(paint(day, size), DAY), (a * 255).astype(np.uint8)]), 90)
    write(folder, "ground-fire.webp", code(half(fire), FIRE), 88)
    n = p["Normal"] / solid
    zero = np.zeros(g["X"].shape, np.float32)
    flow = g.get("flow", zero)
    way = g.get("way", (zero, zero))
    n8 = lambda *v: (np.clip(np.dstack([half(np.asarray(c, np.float32)) for c in v]), 0, 1) * 255 + 0.5).astype(np.uint8)
    write(folder, "shape.jpg", n8(n[..., 0] * 0.5 + 0.5, n[..., 1] * 0.5 + 0.5, sunny), 88)
    write(folder, "kind.jpg", n8(seen(flow), seen(g.get("glow", zero)), seen(g.get("wet", zero))), 90)
    write(folder, "way.jpg", n8(seen(way[0]) * 0.5 + 0.5, seen(way[1]) * 0.5 + 0.5, seen(g.get("runes", zero))), 90)

    p = Passes(src / f"{name}-near.exr")
    day, sunny, fire, a = shares(p)
    solid = np.maximum(a, 1e-3)[..., None]
    day = grade(bleed(day / solid, a), look)
    write(folder, "near.webp", np.dstack([code(paint(day, size * 0.8), DAY), (a * 255).astype(np.uint8)]), 90)
    write(folder, "near-fire.webp", code(half(fire), FIRE), 88)
    more = bleed(np.dstack([p["Position"][..., 2:3], p["sway"][..., :1], a]) / solid, a)
    tall, sway = more[..., 0], more[..., 1]
    write(folder, "near-shape.jpg", n8(sunny, sway, tall / 6), 88)

    p = Passes(src / f"{name}-front.exr")
    a = np.clip(p["Combined"][..., 3], 0, 1)
    c = (clean(p, "Combined_sky") + clean(p, "Combined_sun") + clean(p, "Combined_fire")) * look.get("front", 0.5)
    blur = p["Combined"].shape[1] / 1920 * 9.0
    a2, c = cv2.GaussianBlur(a, (0, 0), blur), cv2.GaussianBlur(c, (0, 0), blur)
    c = grade(c / np.maximum(a2, 1e-3)[..., None], look)
    full = (1920, 1080)
    write(folder, "front.webp", np.dstack([code(half(bleed(c, a2), full), DAY), (half(a2, full) * 255).astype(np.uint8)]), 80)

    p = Passes(src / f"{name}-mirror.exr")
    c = grade(clean(p, "Combined_sky") + clean(p, "Combined_sun") + clean(p, "Combined_fire"), look)
    write(folder, "mirror.webp", code(half(c, full), DAY), 82)

    # A piece of plain stone for the slabs that piles of cards lie on.
    tex, tint = look["slab"]
    c = cv2.imread(str(TEX / tex / "Color.jpg"))[..., ::-1].astype(np.float32) / 255
    bump = cv2.imread(str(TEX / tex / "Displacement.jpg"), 0).astype(np.float32) / 255
    c, bump = (cv2.resize(v[:1536, :1536], (1024, 1024), interpolation=cv2.INTER_AREA) for v in (c, bump))
    gy, gx = np.gradient(cv2.GaussianBlur(bump, (0, 0), 1.0))
    lit_ = np.clip(1 + 9 * (0.66 * gx + 0.75 * gy), 0.4, 1.7)[..., None]
    write(folder, "slab.webp", code(paint(np.ascontiguousarray(grade(c**2.2 * np.float32(tint) * lit_, {**look, "gain": 1})), size), DAY), 84)


def lamps(lands, to):
    """The flames of every land, for the shaders: where on the picture, how large, and how high."""
    rows = []
    for land_ in lands:
        some = [(*on_picture((x, y, z))[0], s, z) for x, y, z, s in getattr(land_, "LAMPS", [])]
        assert len(some) <= 8
        rows += some + [(0, 0, 0, 0)] * (8 - len(some))
    text = ",\n".join("    vec4({:.5f}, {:.5f}, {:.4f}, {:.3f})".format(*r) for r in rows)
    to.write_text(f"// Written by tools/arenas/make.py.\nconst vec4 LAMPS[40] = vec4[40](\n{text});\n")
