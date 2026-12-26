"""Draws the stone table and writes it to data/board.jpg. Needs numpy, scipy and Pillow.

    python make_board.py
"""
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
from scipy.spatial import cKDTree

W, H = 1920, 1080
rng = np.random.default_rng(7)


def noise(*sizes):
    """Smooth random bumps of several sizes, about -1 to 1."""
    layers = [gaussian_filter(rng.standard_normal((H, W)), s, mode="wrap") for s in sizes]
    return sum(layer / layer.std() for layer in layers) / len(layers)


y, x = np.mgrid[0:H, 0:W].astype(float)
# Flagstones: each pixel belongs to its nearest stone, with a joint where two are equally near.
seeds = np.array([(c * 240 + (r % 2) * 120 + rng.uniform(-60, 60), r * 180 + rng.uniform(-34, 34))
                  for r in range(-1, 8) for c in range(-1, 10)])
points = np.stack([x + 9 * noise(14), y * 1.0 + 9 * noise(14)], -1).reshape(-1, 2)
near, stone = cKDTree(seeds).query(points, k=2)
gap = (near[:, 1] - near[:, 0]).reshape(H, W)
tone = rng.uniform(-1, 1, len(seeds))[stone[:, 0]].reshape(H, W)

height = np.clip(gap / 13, 0, 1) ** 0.6 * 5 + noise(1.2, 4, 18) * 0.5
slope_y, slope_x = np.gradient(gaussian_filter(height, 0.8))
light = 1 + 0.09 * tone + 0.07 * noise(2, 30, 90) - 0.42 * (slope_x + slope_y)
light *= 0.42 + 0.58 * np.clip(gap / 9, 0, 1)
far = np.hypot((x - W / 2) / W, (y - H / 2) / H)
light *= 1.18 - 1.15 * far ** 1.6  # brighter in the middle, where the cards are

picture = np.clip(light, 0, 2.2)[..., None] * np.array([46, 62, 62])
Image.fromarray(np.clip(picture, 0, 255).astype(np.uint8)).save(Path(__file__).parent.parent / "data/board.jpg", quality=86)
