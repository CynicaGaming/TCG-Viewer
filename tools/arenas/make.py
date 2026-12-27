"""Makes the pictures of the arenas in data/arenas.

    python make.py mountain [scale] [samples] [part ...]

Needs bpy, numpy, scipy, OpenCV, Pillow, OpenEXR and pyoidn, `fast.c` compiled as it says, and the
scans that `fetch.py` downloads. At full size a land takes about an hour on two cores.
"""
import importlib
import subprocess
import sys
import time

from finish import *

if __name__ == "__main__":
    name, scale, samples = sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 1.0, int(sys.argv[3]) if len(sys.argv) > 3 else 40
    parts = sys.argv[4:]
    if len(parts) != 1:  # each in a process of its own, because together they don't fit in memory
        for part in parts or ["world", "stage", "finish-world", "finish"]:
            subprocess.run([sys.executable, __file__, name, str(scale), str(samples), part], check=True)
        sys.exit()
    land_ = importlib.import_module(name)
    fine = 0.0125 if scale >= 1 else 0.02
    begun = time.time()
    said = lambda what: print(f"{time.time() - begun:.0f}s {what}", flush=True)
    if "world" in parts:
        land_.world(1.4 if scale >= 1 else 1.0)
        render(f"{name}-far", ["far"], samples, scale, BAND)
        render(f"{name}-mid", ["mid"], samples, scale, BAND)
        bpy.context.scene.render.film_transparent = False
        render(f"{name}-sky", [], 4, scale, BAND, hide=["far", "mid"])
        said("world")
    if "stage" in parts:
        land_.stage(fine)
        render(f"{name}-ground", ["ground"], samples, scale)
        said("ground")
        render(f"{name}-near", ["near"], samples, scale, holdout=["ground"])
        said("near")
        render(f"{name}-front", ["front"], 16, scale / 3)
        # A mirror lying where the ground is shows what water there reflects.
        glass = plain("glass", (1, 1, 1), 0.0, 1.0)
        mesh("mirror", [(-20, -9, land_.WATER), (20, -9, land_.WATER), (20, 14, land_.WATER), (-20, 14, land_.WATER)], np.array([[0, 1, 2, 3]]), glass, "mirror")
        render(f"{name}-mirror", ["mirror"], 12, scale / 2, hide=["ground", "front"])
        said("mirror")
    if "finish-world" in parts:
        finish_world(name, land_.LOOK, scale, HERE.parent.parent / "data" / "arenas" / name)
        said("finish-world")
    if "finish" in parts:
        seed(land_.SEED)
        g = land_.ground(fine)
        finish(name, g, land_.LOOK, scale, HERE.parent.parent / "data" / "arenas" / name)
        lamps([importlib.import_module(n) for n in ("plains", "island", "swamp", "mountain", "forest")], HERE.parent.parent / "data" / "arenas" / "lamps.glsl")
        said("finish")
