#!/usr/bin/env python3
"""Makes the formed concrete a TerrainPath's curbs (and gutter pans) are
drawn with (see README.md), from nothing but random numbers: Axcenity's
own work, CC0 like the rest of this folder. It writes three 1024 x 1024
JPEGs covering 1.5 m each way:

  curb_color.jpg     the colour (grey, sRGB, averaging 0.62 in linear
                     light, like the built-in materials, so the curb's
                     Color is the colour it shows)
  curb_normal.jpg    the OpenGL normal map
  curb_rough_ao.jpg  roughness in red, ambient occlusion in green

    python3 -I assets/roads/textures/curb.py

A curb is slipformed or cast against steel forms and its top and face
finished with a steel float, not broomed as a sidewalk is: smoother, a
little denser and less rough. What it draws, finest first: sand grains;
the cement paste's fine skin, smooth with the float's long, faint
strokes running along the picture (the texture's U: along the curb);
"bug holes", the small air voids a form leaves on the face, a few
millimetres across; the aggregate showing through a little where the
paste wore off; and a broad, soft mottle, as cured concrete is never one
grey. Every layer is made by filtering noise in its frequencies, so the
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
    rng = np.random.default_rng(20261225)
    ys, xs = np.mgrid[0:SIZE, 0:SIZE].astype(np.float64)

    # The float's strokes: long along the picture (across it here is the
    # texture's U), faint, wandering a little.
    strokes = filtered(rng, 60.0, 1.4)
    wander = filtered(rng, 120.0, 300.0) * (3.0 / MM)
    strokes = sample(strokes, xs, ys + wander)

    grain = filtered(rng, 0.7, 0.7)
    wave = filtered(rng, 180.0, 180.0)
    # Bug holes: few and small on a floated face, a handful larger.
    holes = pores(rng, 500, 0.6, 1.4) + 0.9 * pores(rng, 70, 1.8, 3.6)
    holes = np.clip(holes, 0.0, 1.0)
    # The aggregate a little proud where the paste is worn: soft blobs.
    stones = np.clip(filtered(rng, 3.0, 3.0) - 1.3, 0.0, None)

    # Height in millimetres. The broad wave is shallow: its swells are
    # few to a copy, so stronger they make a grid where the map tiles (2026-12-26).
    height = 0.05 * strokes + 0.05 * grain + 0.1 * wave + 0.08 * stones - 0.6 * holes

    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / (2.0 * MM)
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / (2.0 * MM)
    normal = np.dstack([-dx, dy, np.ones_like(dx)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)

    # Colour: the paste a little lighter and smoother than a sidewalk's,
    # the worn aggregate a touch darker and warmer, broad mottle, the
    # holes dark with dirt. The mottle faint, like the wave.
    specks = filtered(rng, 0.6, 0.6)
    mottle = filtered(rng, 70.0, 70.0) + 0.2 * filtered(rng, 220.0, 220.0)
    grey = (
        1.0
        + 0.025 * specks
        + 0.02 * mottle
        + 0.012 * np.clip(strokes, -2.5, 2.5)
        - 0.05 * np.clip(stones, 0, 2)
        - 0.35 * holes
    )
    grey *= 0.62 / grey.mean()
    warm = 1.0 - 0.02 * np.clip(stones, 0, 2)
    rgb = np.dstack([grey, grey * (0.5 + 0.5 * warm), grey * warm])
    srgb = np.where(rgb <= 0.0031308, 12.92 * rgb, 1.055 * np.clip(rgb, 0, 1) ** (1 / 2.4) - 0.055)

    rough = np.clip(0.78 + 0.05 * np.clip(stones, 0, 2) - 0.02 * np.clip(strokes, -2, 2) + 0.1 * holes + 0.02 * mottle, 0.0, 1.0)
    occlusion = np.clip(1.0 - 0.6 * holes, 0.0, 1.0)

    def save(name, channels):
        pixels = np.clip(np.round(channels * 255.0), 0, 255).astype(np.uint8)
        Image.fromarray(pixels).save(HERE / name, quality=90)

    save("curb_color.jpg", srgb)
    save("curb_normal.jpg", normal * 0.5 + 0.5)
    save("curb_rough_ao.jpg", np.dstack([rough, occlusion, np.zeros_like(rough)]))


if __name__ == "__main__":
    main()
