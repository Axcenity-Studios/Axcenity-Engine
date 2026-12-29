#!/usr/bin/env python3
"""Makes the dressed stone a stone arch bridge is built of (see
README.md), from nothing but random numbers: Axcenity's own work, CC0
like the rest of this folder. It writes three 1024 x 1024 JPEGs covering
3.2 m each way:

  ashlar_color.jpg     the colour (sRGB): a weathered buff limestone,
                       each block a little lighter, darker, warmer or
                       greyer than the next, the mortar paler
  ashlar_normal.jpg    the OpenGL normal map
  ashlar_rough_ao.jpg  roughness in red, ambient occlusion in green

and the same three as ashlar_plain_*.jpg: one dressed face of the same
stone with no joints, for stones cut one by one (an arch's voussoirs).

    python3 -I assets/roads/textures/ashlar.py

The stone is coursed ashlar: six courses of 0.45 to 0.6 m (the
picture's V runs down the wall), each of blocks 0.7 to 1.5 m long (along
the picture, U), their joints staggered from course to course. Each
block's face is tooled flat but not polished: a broad, shallow swell, a
fine grain and a few pits, its edges dressed off in a 20 mm round that
wanders a little and is chipped here and there, a little grime gathered
along its foot, rain streaks run down it and darker weathered patches.
The joints are 18 mm of pale grey-beige lime mortar, set 10 mm back. After a change, rerun
`python3 scripts/asset-credits.py`.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts"))
import tile_evening  # noqa: E402

SIZE = 1024
# Millimetres a pixel: the picture covers 3.2 m.
WIDE = 3200.0
MM = WIDE / SIZE
COURSES = [600.0, 500.0, 550.0, 450.0, 600.0, 500.0]
SHORTEST, LONGEST = 700.0, 1500.0
JOINT, ROUND, SET_BACK = 18.0, 20.0, 10.0
HERE = Path(__file__).resolve().parent


def filtered(rng, width, tall=None):
    """Seamless noise, standard deviation 1, blurred `width` pixels across
    and `tall` (or `width`) down."""
    tall = width if tall is None else tall
    noise = rng.standard_normal((SIZE, SIZE))
    f = np.fft.fftfreq(SIZE)
    gain = np.exp(-2.0 * np.pi**2 * (tall**2 * f[:, None] ** 2 + width**2 * f[None, :] ** 2))
    out = np.real(np.fft.ifft2(np.fft.fft2(noise) * gain))
    return out / out.std()


def main():
    for plain in (False, True):
        make(plain)


def make(plain):
    """One set of maps: coursed blocks, or with `plain` one face of the
    same stone all over."""
    rng = np.random.default_rng(20261225)
    ys, xs = (np.mgrid[0:SIZE, 0:SIZE].astype(np.float64) + 0.5) * MM
    tops = np.concatenate([[0.0], np.cumsum(COURSES)])
    course = np.searchsorted(tops, ys, side="right") - 1
    # Each course's blocks: lengths that add up to the picture's width
    # (so it repeats), shifted along by a roll of its own.
    starts, block_of = [], np.zeros((SIZE, SIZE), dtype=int)
    u = np.zeros((SIZE, SIZE))
    length = np.zeros((SIZE, SIZE))
    count = 0
    for c in range(len(COURSES)):
        lengths = []
        while sum(lengths) < WIDE - SHORTEST:
            lengths.append(rng.uniform(SHORTEST, LONGEST))
        lengths = np.array(lengths) * WIDE / sum(lengths)
        edges = np.concatenate([[0.0], np.cumsum(lengths)])
        phase = rng.uniform(0.0, WIDE)
        rows = course == c
        x = (xs[rows] + phase) % WIDE
        k = np.clip(np.searchsorted(edges, x, side="right") - 1, 0, len(lengths) - 1)
        block_of[rows] = count + k
        u[rows] = x - edges[k]
        length[rows] = lengths[k]
        count += len(lengths)
        starts.append(count)
    v = ys - tops[course]
    tall = np.array(COURSES)[course]
    # How far each pixel is inside its block's face, past the joint.
    # The dressed edges wander a few millimetres and are chipped here and
    # there.
    wander = filtered(rng, 2.5)
    chips = np.clip(filtered(rng, 3.0) - 1.6, 0.0, None)
    edge = np.minimum.reduce([u, length - u, v, tall - v]) - JOINT / 2.0
    edge += 2.5 * wander - 14.0 * chips * (edge < 30.0)
    if plain:
        # One block's face all over: no joints, no rounds.
        block_of[:] = 0
        u, length = xs, np.full_like(xs, WIDE)
        v, tall = ys, np.full_like(ys, WIDE)
        edge = np.full_like(xs, ROUND * 4.0)
    inside = edge > 0.0

    # Each block's own tone, tint and swell.
    tone = np.exp(rng.normal(0.0, 0.1, count))
    warm = rng.normal(0.0, 0.035, count)
    swell = rng.uniform(1.0, 3.0, count) if not plain else np.zeros(count)
    block = block_of

    grain = filtered(rng, 0.7)
    tooling = filtered(rng, 3.0)
    mottle = filtered(rng, 18.0)
    broad = filtered(rng, 60.0)
    pits = np.clip(filtered(rng, 1.2) - 2.3, 0.0, None)
    # Rain's streaks down the wall, and its darker weathering in patches.
    streaks = np.clip(filtered(rng, 7.0, 120.0), 0.0, None)
    weathered = np.clip(filtered(rng, 28.0), 0.0, None)

    # Height in millimetres: the face's swell (highest in its middle),
    # tooling, grain and pits; the round where it's dressed off; the
    # mortar set back.
    du = np.clip(u / length, 0.0, 1.0) - 0.5
    dv = np.clip(v / tall, 0.0, 1.0) - 0.5
    face = (
        swell[block] * (1.0 - 4.0 * du * du) * (1.0 - 4.0 * dv * dv)
        + 0.5 * tooling
        + 0.12 * grain
        + 0.5 * mottle
        - 1.5 * pits
    )
    rounded = np.clip(edge / ROUND, 0.0, 1.0)
    dressed = face - (1.0 - np.sqrt(1.0 - (1.0 - rounded) ** 2)) * ROUND * 0.6
    mortar = -SET_BACK + 0.3 * grain
    height = np.where(inside, dressed, mortar)

    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / (2.0 * MM)
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / (2.0 * MM)
    normal = np.dstack([-dx, dy, np.ones_like(dx)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)

    # Colour in linear light: buff limestone in each block's tone, a
    # little warmer or greyer, its grain and mottle, darker in its pits
    # and in the grime along its foot; the mortar paler and flatter.
    buff = np.array([0.42, 0.38, 0.32])
    foot = np.clip(1.0 - (tall - v) / 120.0, 0.0, 1.0) * (not plain)
    fine = (1.0 - 0.35 * np.clip(pits, 0.0, 1.0)) * (0.9 + 0.1 * rounded)
    fine *= 1.0 - 0.18 * foot * (0.6 + 0.4 * mottle.clip(-1, 1))
    weathering = 0.05 * streaks + 0.07 * weathered

    def shaded(tone, warm, broad_light, weathered):
        tint = np.stack([1.0 + warm[block], np.ones_like(warm[block]), 1.0 - warm[block]], axis=-1)
        return buff * tone[block][..., None] * tint * (broad_light * weathered * fine)[..., None]

    # The stone as first made, whose average colour it keeps.
    first = shaded(
        tone,
        warm,
        1.0 + 0.06 * grain + 0.05 * tooling + 0.1 * mottle + 0.06 * broad,
        1.0 - weathering,
    )
    # Tiled, the first stone's few broad patches and its palest and
    # darkest blocks came back as a grid in every copy (2026-12-26). The
    # broad mottle, patches and weathering are fainter, and each block's
    # brightness is drawn halfway to the wall's (its mottle and weathering
    # add up to a shade of its own), but it keeps its warmth or greyness,
    # all but the few warmest and greyest.
    stone = shaded(
        tone**0.7,
        np.clip(warm, -0.06, 0.06),
        1.0 + 0.06 * grain + 0.05 * tooling + 0.06 * mottle + 0.02 * broad,
        1.0 - weathering.mean() - 0.5 * (weathering - weathering.mean()),
    )
    if not plain:
        light = stone @ tile_evening.LUMA
        evened = tile_evening.regions_evened(light, np.where(inside, block, count), 0.5)
        stone *= (evened / light)[..., None]
    stone *= first[inside].mean(0) / stone[inside].mean(0)
    lime = np.array([0.43, 0.4, 0.35]) * (1.0 + 0.08 * grain - 0.1 * streaks)[..., None]
    linear = np.clip(np.where(inside[..., None], stone, lime), 0.0, 1.0)
    srgb = np.where(linear <= 0.0031308, 12.92 * linear, 1.055 * linear ** (1 / 2.4) - 0.055)

    rough = np.where(inside, 0.86 + 0.04 * grain + 0.06 * np.clip(pits, 0, 1), 0.95)
    occlusion = np.where(inside, 0.72 + 0.28 * rounded - 0.2 * np.clip(pits, 0, 1), 0.7)

    def save(name, channels):
        pixels = np.clip(np.round(channels * 255.0), 0, 255).astype(np.uint8)
        Image.fromarray(pixels).save(HERE / name, quality=90)

    stem = "ashlar_plain" if plain else "ashlar"
    save(f"{stem}_color.jpg", srgb)
    save(f"{stem}_normal.jpg", normal * 0.5 + 0.5)
    save(f"{stem}_rough_ao.jpg", np.dstack([np.clip(rough, 0, 1), np.clip(occlusion, 0, 1), np.zeros_like(rough)]))


if __name__ == "__main__":
    main()
