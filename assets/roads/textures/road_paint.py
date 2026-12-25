#!/usr/bin/env python3
"""Makes the worn road paint a TerrainPath's bike lane markings are drawn
with (see README.md), from nothing but random numbers: Axcenity's own
work, CC0 like the rest of this folder. It writes three 1024 x 1024
JPEGs covering 1.2 m each way:

  road_paint_color.jpg     the colour (a pale grey, sRGB, averaging 0.62
                           in linear light, like the built-in materials,
                           so a marking's Color is the colour it shows:
                           white, or a bike lane's green)
  road_paint_normal.jpg    the OpenGL normal map
  road_paint_rough_ao.jpg  roughness in red, ambient occlusion in green

    python3 -I assets/roads/textures/road_paint.py

Paint on a road is a film a fraction of a millimetre thick over the
asphalt, so the asphalt's stones show through it as bumps (the normal
map is the stones under the film), and traffic scuffs it off their tops
first: there the dark stone shows, in specks, and in a few wider worn
patches where the film has thinned. Every layer is made by filtering
noise in its frequencies, so the picture repeats without a seam. After a
change, rerun `python3 scripts/asset-credits.py`.
"""

from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 1024
# Millimetres a pixel: the picture covers 1.2 m.
MM = 1200.0 / SIZE
HERE = Path(__file__).resolve().parent


def filtered(rng, width):
    """Seamless noise, standard deviation 1, blurred `width` pixels."""
    noise = rng.standard_normal((SIZE, SIZE))
    fy = np.fft.fftfreq(SIZE)[:, None]
    fx = np.fft.fftfreq(SIZE)[None, :]
    gain = np.exp(-2.0 * np.pi**2 * (fx**2 + fy**2) * width**2)
    out = np.real(np.fft.ifft2(np.fft.fft2(noise) * gain))
    return out / out.std()


def stones(rng, count, smallest, largest):
    """`count` rounded stones `smallest` to `largest` pixels across their
    radius, as heights 0 to 1, wrapping round the picture's edges."""
    out = np.zeros((SIZE, SIZE))
    for _ in range(count):
        r = rng.uniform(smallest, largest)
        cx, cy = rng.uniform(0, SIZE, 2)
        squash = rng.uniform(0.6, 1.0)
        turn = rng.uniform(0, np.pi)
        reach = int(np.ceil(r)) + 1
        ys = np.arange(int(cy) - reach, int(cy) + reach + 1)
        xs = np.arange(int(cx) - reach, int(cx) + reach + 1)
        dx = xs[None, :] - cx
        dy = ys[:, None] - cy
        u = (dx * np.cos(turn) + dy * np.sin(turn)) / r
        v = (-dx * np.sin(turn) + dy * np.cos(turn)) / (r * squash)
        top = np.sqrt(np.clip(1.0 - u * u - v * v, 0.0, 1.0)) * rng.uniform(0.6, 1.0)
        block = np.ix_(ys % SIZE, xs % SIZE)
        out[block] = np.maximum(out[block], top)
    return out


def main():
    rng = np.random.default_rng(20261225)
    # The asphalt's stones (4 to 10 mm across), packed among finer grit.
    rock = stones(rng, 9000, 2.0 / MM, 5.0 / MM)
    grit = filtered(rng, 0.8)
    # Height in millimetres: the stones under the film, the film itself
    # smoothing the grit a little.
    height = 0.9 * rock + 0.05 * grit + 0.25 * filtered(rng, 60.0)

    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / (2.0 * MM)
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / (2.0 * MM)
    normal = np.dstack([-dx, dy, np.ones_like(dx)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)

    # Wear: the film is scuffed off the highest stone tops everywhere,
    # and off lower ones too in a few broad thinned patches.
    thin = np.clip(filtered(rng, 70.0) * 0.55 + 0.15 * filtered(rng, 12.0) - 0.2, 0.0, 1.0)
    bare = np.clip((rock - (0.74 - 0.45 * thin)) * 5.0, 0.0, 1.0)
    # Dirt in the hollows between stones, a faint mottle of grime.
    hollow = np.clip(0.35 - rock, 0.0, 0.35) / 0.35
    grime = filtered(rng, 150.0)
    paint = 1.0 - 0.06 * hollow + 0.03 * grime + 0.02 * grit
    stone = 0.12 + 0.04 * grit
    linear = paint * (1.0 - bare) + stone * bare
    linear = linear * (1.0 - 0.08 * thin)
    linear *= 0.62 / linear.mean()
    srgb = np.where(
        linear <= 0.0031308,
        12.92 * linear,
        1.055 * np.clip(linear, 0, 1) ** (1 / 2.4) - 0.055,
    )

    # Matte, as worn thermoplastic is: any glossier and a green lane
    # glares almost white looking into a low sun.
    rough = np.clip(0.72 + 0.2 * bare + 0.08 * hollow + 0.06 * thin, 0.0, 1.0)
    occlusion = np.clip(1.0 - 0.35 * hollow, 0.0, 1.0)

    def save(name, channels):
        pixels = np.clip(np.round(channels * 255.0), 0, 255).astype(np.uint8)
        Image.fromarray(pixels).save(HERE / name, quality=90)

    save("road_paint_color.jpg", np.dstack([srgb] * 3))
    save("road_paint_normal.jpg", normal * 0.5 + 0.5)
    save("road_paint_rough_ao.jpg", np.dstack([rough, occlusion, np.zeros_like(rough)]))


if __name__ == "__main__":
    main()
