#!/usr/bin/env python3
"""Makes the broom-finished concrete a TerrainPath's sidewalk slabs are
drawn with (see README.md), from nothing but random numbers: Axcenity's
own work, CC0 like the rest of this folder. It writes three 1024 x 1024
JPEGs covering 1.5 m (one slab) each way:

  sidewalk_color.jpg     the colour (grey, sRGB, averaging 0.62 in linear
                         light, like the built-in materials, so the
                         sidewalk's Color is the colour it shows)
  sidewalk_normal.jpg    the OpenGL normal map
  sidewalk_rough_ao.jpg  roughness in red, ambient occlusion in green

    python3 -I assets/roads/textures/sidewalk.py

What it draws, finest first: sand grains a millimetre or two across; the
broom's strokes, fine ridges and grooves running down the picture (the
texture's V: across a sidewalk, and along the curb on a curb ramp, as
a broom is drawn over the wet concrete for grip), each sweep a little stronger or weaker and wandering a
little; pores, small air holes the broom opened; and a faint trowel
wave. Every layer is made by filtering noise in its frequencies, so the
picture repeats without a seam. After a change, rerun
`python3 scripts/asset-credits.py`.
"""

from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
# Millimetres a pixel: the picture covers 1.5 m.
MM = 1500.0 / SIZE
HERE = Path(__file__).resolve().parent


def filtered(rng, across, down):
    """Seamless noise, standard deviation 1, blurred `across` pixels
    across the picture and `down` pixels down it (Gaussian widths)."""
    noise = rng.standard_normal((SIZE, SIZE))
    fy = np.fft.fftfreq(SIZE)[:, None]
    fx = np.fft.fftfreq(SIZE)[None, :]
    gain = np.exp(-2.0 * np.pi**2 * ((fx * across) ** 2 + (fy * down) ** 2))
    out = np.real(np.fft.ifft2(np.fft.fft2(noise) * gain))
    return out / out.std()


def sample(image, x, y):
    """`image` at (x, y) in pixels, wrapping round, eased between pixels."""
    x0 = np.floor(x).astype(int)
    y0 = np.floor(y).astype(int)
    tx = x - x0
    ty = y - y0
    at = lambda dy, dx: image[(y0 + dy) % SIZE, (x0 + dx) % SIZE]
    top = at(0, 0) * (1 - tx) + at(0, 1) * tx
    bottom = at(1, 0) * (1 - tx) + at(1, 1) * tx
    return top * (1 - ty) + bottom * ty


def pores(rng, count, smallest, largest):
    """`count` round pits, `smallest` to `largest` pixels across their
    radius, as depths 0 to 1, wrapping round the picture's edges."""
    out = np.zeros((SIZE, SIZE))
    for _ in range(count):
        r = rng.uniform(smallest, largest)
        cx, cy = rng.uniform(0, SIZE, 2)
        reach = int(np.ceil(r * 1.6)) + 1
        ys = np.arange(int(cy) - reach, int(cy) + reach + 1)
        xs = np.arange(int(cx) - reach, int(cx) + reach + 1)
        d2 = ((xs[None, :] - cx) ** 2 + (ys[:, None] - cy) ** 2) / (r * r)
        pit = np.clip(1.0 - d2, 0.0, 1.0) ** 0.6
        block = np.ix_(ys % SIZE, xs % SIZE)
        out[block] = np.maximum(out[block], pit)
    return out


def main():
    rng = np.random.default_rng(20261224)
    ys, xs = np.mgrid[0:SIZE, 0:SIZE].astype(np.float64)

    # The broom's strokes: long down the picture, fine across it, each
    # sweep's strength changing across the picture and the strokes
    # wandering a few millimetres sideways as the broom was drawn.
    strokes = filtered(rng, 0.9, 40.0) + 0.6 * filtered(rng, 0.6, 18.0)
    sweeps = 0.85 + 0.15 * np.tanh(filtered(rng, 40.0, 400.0))
    wander = filtered(rng, 300.0, 120.0) * (4.0 / MM)
    strokes = sample(strokes, xs + wander, ys)
    broom = strokes * sweeps

    grain = filtered(rng, 0.7, 0.7)
    wave = filtered(rng, 140.0, 140.0)
    holes = pores(rng, 1400, 0.6, 1.6) + 0.8 * pores(rng, 140, 1.8, 3.2)
    holes = np.clip(holes, 0.0, 1.0)

    # Height in millimetres. The broad wave, the sweeps and the mottle
    # are faint: they're few to a copy, so stronger they make a grid where the map tiles (2026-12-26).
    height = 0.24 * broom + 0.09 * grain + 0.15 * wave - 0.7 * holes

    # Normal: the slope across one pixel each way (OpenGL: green up).
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / (2.0 * MM)
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / (2.0 * MM)
    normal = np.dstack([-dx, dy, np.ones_like(dx)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)

    # Colour: sand grains a little lighter and darker, a few dark
    # aggregate flecks, the grooves and pores a little darker with dust.
    specks = filtered(rng, 0.6, 0.6)
    flecks = np.clip(filtered(rng, 0.8, 0.8) - 2.6, 0.0, None)
    mottle = filtered(rng, 90.0, 90.0)
    grey = (
        1.0
        + 0.045 * specks
        - 0.12 * flecks
        + 0.012 * mottle
        + 0.022 * np.clip(broom, -2.5, 2.5)
        - 0.3 * holes
    )
    grey *= 0.62 / grey.mean()
    srgb = np.where(grey <= 0.0031308, 12.92 * grey, 1.055 * np.clip(grey, 0, 1) ** (1 / 2.4) - 0.055)

    rough = np.clip(0.9 - 0.03 * np.clip(broom, -2, 2) + 0.08 * holes, 0.0, 1.0)
    occlusion = np.clip(1.0 - 0.55 * holes - 0.05 * np.clip(-broom, 0, 2), 0.0, 1.0)

    def save(name, channels):
        pixels = np.clip(np.round(channels * 255.0), 0, 255).astype(np.uint8)
        Image.fromarray(pixels).save(HERE / name, quality=90)

    save("sidewalk_color.jpg", np.dstack([srgb] * 3))
    save("sidewalk_normal.jpg", normal * 0.5 + 0.5)
    save("sidewalk_rough_ao.jpg", np.dstack([rough, occlusion, np.zeros_like(rough)]))


if __name__ == "__main__":
    main()
