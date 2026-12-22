"""Draws the site's wallpaper, waves of fruit from far to near, and its depth map.

usage: waves.py WIDTH HEIGHT OUT.webp [DEPTH.webp]
"""
import sys

import numpy as np
from PIL import Image

width, height = int(sys.argv[1]), int(sys.argv[2])
picture_path, depth_path = sys.argv[3], sys.argv[4] if len(sys.argv) > 4 else None
oversample = 2
depth_width = 756
foam = 0.0065

top, bottom, cream = "#1c1420", "#43235c", "#fff6ec"
waves = ["#38286f", "#5a3fb0", "#8b5cff", "#c451b4", "#ff4d8d", "#ff8160", "#ffb533"]


def rgb(colour):
    return np.array([int(colour[i:i + 2], 16) for i in (1, 3, 5)], np.float32)


w, h = width * oversample, height * oversample
x = np.linspace(0, 1, w, dtype=np.float32) * (width / height) / (1800 / 771)
y = np.linspace(0, 1, h, dtype=np.float32)[:, None]
blend = np.clip(y / 0.6, 0, 1)[..., None]
picture = np.broadcast_to(rgb(top) * (1 - blend) + rgb(bottom) * blend, (h, w, 3)).copy()
depth = np.broadcast_to(0.05 * y, (h, w)).copy()
draw = np.random.default_rng(8)

for index, colour in enumerate(waves):
    near = (index + 1) / len(waves)
    crest = 0.3 + 0.6 * (index / (len(waves) - 1)) ** 1.1
    line = np.full(w, crest, np.float32)
    for cycles, swing in ((1.3, 0.05), (2.7, 0.024), (5.1, 0.007)):
        line += swing * (0.7 + 0.5 * near) * np.sin(
            2 * np.pi * (cycles * (1.25 - 0.4 * near) * x + draw.random()))
    below = y - line
    inside = below >= 0
    edge = foam * (0.35 + 0.9 * near)
    shade = 1 - 0.42 * np.clip(below / 0.3, 0, 1) ** 0.8
    band = rgb(colour) * shade[..., None]
    band = np.where((below < edge)[..., None], rgb(cream) * (0.45 + 0.55 * near) + rgb(colour) * 0.55 * (1 - near), band)
    cast = np.clip(1 + below / (0.05 * near), 0, 1) * ~inside
    picture *= (1 - 0.35 * cast)[..., None]
    picture = np.where(inside[..., None], band, picture)
    depth = np.where(inside, np.clip(0.12 + 0.8 * near + 0.1 * np.clip(below / 0.3, 0, 1), 0, 1), depth)

image = Image.fromarray(np.clip(picture, 0, 255).astype(np.uint8), "RGB")
image.resize((width, height), Image.LANCZOS).save(picture_path, quality=88, method=6)
if depth_path:
    size = (depth_width, round(depth_width * height / width))
    Image.fromarray((depth * 255).astype(np.uint8), "L").resize(size, Image.BOX).save(depth_path, quality=92, method=6)
