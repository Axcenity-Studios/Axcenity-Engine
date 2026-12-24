#!/usr/bin/env python3
"""Makes the roadside hardware's galvanized steel maps: the zinc a
guardrail, its posts and its end terminals are drawn with
(`crates/procedural/src/road_props/guardrails.rs`), and the same zinc
weathered, with rust where water and soil sit. Nothing is downloaded:
every map is worked out here from random numbers with a fixed seed, so
the files are our own (CC0, see README.md) and the same each run.

For each it writes three 1024 x 1024 JPEGs, seamless, one copy covering
8 units (2.8 m):

  <name>_color.jpg     the colour (sRGB). The zinc is near grey, so a
                       part's Color tints it; the rust is brown.
  <name>_normal.jpg    the OpenGL normal map (green up the image).
  <name>_rough_ao.jpg  roughness in red, ambient occlusion in green
                       (linear), metalness in blue.

galvanized: hot-dip zinc. Spangle (crystals of zinc 5 to 20 mm across,
each a shade lighter or darker, their edges faintly raised), soft broad
mottling where the coat cooled unevenly, dull grey runs of zinc oxide
down it, and roughness varying with all three.

galvanized_weathered: the same zinc, rusting along the image's foot (the
bottom 300 mm, most in the last 50) in runs that climb a little way up,
as a post rusts where it leaves the ground. Texture V runs down the
picture, so a post's coordinates put the ground at the bottom row.

    python3 -I assets/roads/hardware/make.py
"""

from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
TILE_M = 8 * 0.35
PX = TILE_M / SIZE
TARGET = 0.62
HERE = Path(__file__).resolve().parent


def blur(a, sx, sy=None):
    sy = sx if sy is None else sy
    f = np.fft.fftfreq(SIZE, d=PX)
    k = np.exp(-2 * np.pi**2 * ((f[None, :] * sx) ** 2 + (f[:, None] * sy) ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(a) * k))


def noise(rng, sx, sy=None):
    n = blur(rng.standard_normal((SIZE, SIZE)), sx, sy)
    return (n - n.mean()) / (n.std() + 1e-9)


def to_srgb(linear):
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * np.power(linear, 1 / 2.4) - 0.055)


def normals(height):
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / (2 * PX)
    dup = (np.roll(height, 1, axis=0) - np.roll(height, -1, axis=0)) / (2 * PX)
    n = np.stack([-dx, -dup, np.ones_like(dx)], axis=-1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def spangle(rng, cell_m):
    """Zinc crystals: a seamless Voronoi of jittered points about `cell_m`
    apart. Gives each pixel its crystal's shade (-1..1) and how near it is
    to a crystal's edge (1 on it)."""
    cells = int(round(TILE_M / cell_m))
    pitch = SIZE / cells
    jitter = rng.random((cells, cells, 2))
    shade = rng.uniform(-1, 1, (cells, cells))
    yy, xx = np.mgrid[0:SIZE, 0:SIZE] + 0.5
    cx, cy = (xx // pitch).astype(int), (yy // pitch).astype(int)
    best = np.full((SIZE, SIZE), np.inf)
    second = np.full((SIZE, SIZE), np.inf)
    out = np.zeros((SIZE, SIZE))
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            gx, gy = cx + dx, cy + dy
            wx, wy = gx % cells, gy % cells
            px = (gx + jitter[wy, wx, 0]) * pitch
            py = (gy + jitter[wy, wx, 1]) * pitch
            d = np.hypot(xx - px, yy - py)
            nearer = d < best
            second = np.where(nearer, best, np.minimum(second, d))
            out = np.where(nearer, shade[wy, wx], out)
            best = np.where(nearer, d, best)
    edge = np.clip(1.0 - (second - best) / 2.0, 0.0, 1.0)
    return out, edge


def zinc(rng):
    big, big_edge = spangle(rng, 0.016)
    small, small_edge = spangle(rng, 0.006)
    crystals = 0.7 * big + 0.3 * small
    edges = np.maximum(big_edge, 0.5 * small_edge)
    mottle = noise(rng, 0.12, 0.2)
    cloud = noise(rng, 0.035)
    # Runs of dull oxide down the steel (along the image's height).
    runs = np.clip(noise(rng, 0.06, 0.3) - 0.5, 0, None)
    grey = 1.0 + 0.07 * crystals + 0.05 * mottle + 0.025 * cloud - 0.05 * runs - 0.04 * edges
    rough = 0.58 + 0.05 * crystals + 0.06 * np.clip(mottle, -1.5, 1.5) + 0.12 * runs
    # Weathered zinc's dull oxide scatters as much as it mirrors.
    metal = 0.8 - 0.2 * runs
    height = 0.00004 * edges + 0.00002 * noise(rng, 0.002)
    return grey, rough, metal, height


def save(name, rgb, rough, ao, metal, height):
    color = (to_srgb(rgb) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(color, "RGB").save(HERE / f"{name}_color.jpg", quality=88)
    n = normals(height)
    Image.fromarray(((n * 0.5 + 0.5) * 255 + 0.5).astype(np.uint8), "RGB").save(
        HERE / f"{name}_normal.jpg", quality=90
    )
    packed = np.stack([np.clip(rough, 0, 1), np.clip(ao, 0, 1), np.clip(metal, 0, 1)], axis=-1)
    Image.fromarray((packed * 255 + 0.5).astype(np.uint8), "RGB").save(
        HERE / f"{name}_rough_ao.jpg", quality=90
    )


def main():
    rng = np.random.default_rng(1905)
    grey, rough, metal, height = zinc(rng)
    grey = grey / grey.mean() * TARGET
    rgb = np.repeat(grey[..., None], 3, axis=-1) * np.array([0.99, 1.0, 1.01])
    ao = np.ones((SIZE, SIZE))
    save("galvanized", rgb, rough, ao, metal, height)

    # Rust from the foot up: metres above the image's bottom row.
    up = (SIZE - 1 - np.arange(SIZE) + 0.5)[:, None] * PX * np.ones((1, SIZE))
    # A ragged line the rust reaches, higher in runs.
    reach = 0.05 + 0.025 * noise(rng, 0.03, 0.5)[0][None, :]
    runs = np.clip(noise(rng, 0.02, 0.6)[0][None, :] - 0.8, 0, None)
    reach = reach + 0.08 * runs
    speckle = noise(rng, 0.004)
    rust = np.clip(1.0 - up / np.maximum(reach, 0.01), 0.0, 1.0) ** 0.5
    rust = rust * np.clip(0.75 + 0.35 * speckle, 0, 1)
    # Freckles of rust a little higher, fading by 300 mm.
    freckles = np.clip(noise(rng, 0.003) - 2.0, 0, None) * np.clip(1.0 - up / 0.3, 0, 1)
    rust = np.clip(np.maximum(rust, 1.5 * freckles), 0, 1)
    shade = 0.75 + 0.25 * noise(rng, 0.01)
    brown = np.stack([0.32 * shade, 0.13 * shade, 0.05 * shade], axis=-1)
    weathered = rgb * (1 - rust[..., None]) + brown * rust[..., None]
    w_rough = rough * (1 - rust) + 0.85 * rust
    w_metal = metal * (1 - rust)
    w_ao = 1.0 - 0.25 * rust
    w_height = height + 0.0002 * rust * (1 + 0.5 * speckle)
    save("galvanized_weathered", weathered, w_rough, w_ao, w_metal, w_height)


if __name__ == "__main__":
    main()
