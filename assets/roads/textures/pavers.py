#!/usr/bin/env python3
"""Makes the brick pavers a TerrainPath's planting strip of Pavers is drawn
with (see README.md), from nothing but random numbers: Axcenity's own
work, CC0 like the rest of this folder. It writes three 1024 x 1024 JPEGs
covering 1.2 m each way, 6 pavers along and 12 courses across:

  pavers_color.jpg     the colour (sRGB): near grey, each paver a little
                       lighter, darker, redder or browner than the next,
                       averaging 0.62 in linear light like the built-in
                       materials, so the strip's Color is the colour it shows
  pavers_normal.jpg    the OpenGL normal map
  pavers_rough_ao.jpg  roughness in red, ambient occlusion in green

    python3 -I assets/roads/textures/pavers.py

Pavers are 200 by 100 mm, laid in running bond with their long sides
along the picture (the texture's U, along the strip), each course half a
paver on from the last. Each has a 4 mm chamfer round its top, a slight
tilt of its own and a fine sandy grain; the joints between them are 4 mm
of dark jointing sand, 6 mm down. After a change, rerun
`python3 scripts/asset-credits.py`.
"""

from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
# Millimetres a pixel: the picture covers 1.2 m.
MM = 1200.0 / SIZE
LONG, SHORT, JOINT, CHAMFER, SUNK = 200.0, 100.0, 4.0, 4.0, 6.0
HERE = Path(__file__).resolve().parent


def filtered(rng, width):
    """Seamless noise, standard deviation 1, blurred `width` pixels."""
    noise = rng.standard_normal((SIZE, SIZE))
    f = np.fft.fftfreq(SIZE)
    gain = np.exp(-2.0 * np.pi**2 * width**2 * (f[:, None] ** 2 + f[None, :] ** 2))
    out = np.real(np.fft.ifft2(np.fft.fft2(noise) * gain))
    return out / out.std()


def main():
    rng = np.random.default_rng(20261225)
    ys, xs = (np.mgrid[0:SIZE, 0:SIZE].astype(np.float64) + 0.5) * MM
    course = np.floor(ys / SHORT).astype(int)
    shifted = xs + (course % 2) * LONG / 2.0
    column = np.floor(shifted / LONG).astype(int) % int(round(1200 / LONG))
    courses = int(round(1200 / SHORT))
    # Where in its paver each pixel is, and how far from its nearest edge.
    u = shifted % LONG
    v = ys % SHORT
    edge = np.minimum.reduce([u, LONG - u, v, SHORT - v]) - JOINT / 2.0

    # Each paver's own tone, tint and tilt. The tint leans one way only,
    # redder or browner, by its own amount: a tint of its own in each of
    # red, green and blue made some pavers pink, green or blue. Kept
    # close: the palest and most tinted pavers came back in diagonal bands
    # where the map tiles (2026-12-26).
    count = courses * int(round(1200 / LONG))
    index = course % courses * int(round(1200 / LONG)) + column
    tone = np.exp(rng.normal(0.0, 0.13, count) * 0.45)
    tint = rng.normal(0.0, 0.05, (count, 3))
    tint[:, 0] += rng.normal(0.0, 0.03, count)
    lean = np.abs(tint[:, 0] - tint[:, 2]) * 0.45
    browner = tint[:, 1] > 0.0
    tint = lean[:, None] * np.where(browner[:, None], [0.3, 0.1, -0.3], [0.5, -0.1, -0.3])
    tilt = rng.normal(0.0, 0.004, (count, 2))

    grain = filtered(rng, 0.8)
    mottle = filtered(rng, 12.0)
    # Height in millimetres: the paver's top, its chamfer, the joint.
    top = (
        tilt[index, 0] * (u - LONG / 2)
        + tilt[index, 1] * (v - SHORT / 2)
        + 0.08 * grain
        + 0.15 * mottle
    )
    chamfer = np.clip(edge / CHAMFER, 0.0, 1.0)
    inside = edge > 0.0
    height = np.where(inside, top - (1.0 - chamfer) * CHAMFER * 0.7, -SUNK)

    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / (2.0 * MM)
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / (2.0 * MM)
    normal = np.dstack([-dx, dy, np.ones_like(dx)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)

    # Colour: each paver's tone and tint, a fine grain, a little darker at
    # its worn chamfer; the joints dark sand.
    paver = tone[index][..., None] * (1.0 + tint[index]) * (1.0 + 0.05 * grain[..., None] + 0.04 * mottle[..., None])
    paver *= (0.9 + 0.1 * chamfer)[..., None]
    sand = 0.32 * (1.0 + 0.1 * grain)[..., None] * np.array([1.0, 0.97, 0.92])
    linear = np.where(inside[..., None], paver, sand)
    # Grey on average, each of red, green and blue, so the part's colour
    # is the colour it shows.
    linear *= 0.62 / linear.reshape(-1, 3).mean(0)
    linear = np.clip(linear, 0.0, 1.0)
    srgb = np.where(linear <= 0.0031308, 12.92 * linear, 1.055 * linear ** (1 / 2.4) - 0.055)

    rough = np.where(inside, 0.82 + 0.05 * grain, 0.95)
    occlusion = np.where(inside, 0.75 + 0.25 * chamfer, 0.45)

    def save(name, channels):
        pixels = np.clip(np.round(channels * 255.0), 0, 255).astype(np.uint8)
        Image.fromarray(pixels).save(HERE / name, quality=90)

    save("pavers_color.jpg", srgb)
    save("pavers_normal.jpg", normal * 0.5 + 0.5)
    save("pavers_rough_ao.jpg", np.dstack([np.clip(rough, 0, 1), occlusion, np.zeros_like(rough)]))


if __name__ == "__main__":
    main()
