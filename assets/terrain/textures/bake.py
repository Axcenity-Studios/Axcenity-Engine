#!/usr/bin/env python3
"""Makes the Terrain Studio's built-in ground textures from Poly Haven's CC0
sets (see README.md). For each set it writes three 1024 x 1024 JPEGs:

  <name>_color.jpg              the colour map (sRGB)
  <name>_normal.jpg             the OpenGL normal map
  <name>_height_rough_ao.jpg    height in red, roughness in green, ambient
                                occlusion in blue (linear)

    python3 assets/terrain/textures/bake.py <download folder> [name ...]

The download folder holds each set's 1k JPEGs as Poly Haven names them
(<set>_diff_1k.jpg, <set>_nor_gl_1k.jpg, <set>_rough_1k.jpg, <set>_ao_1k.jpg,
<set>_disp_1k.jpg); with --fetch it downloads them there first. Names after
the folder (`leaf_litter`...) bake only those sets.
"""

import json
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image

# Our name -> Poly Haven set.
SETS = {
    "grass": "leafy_grass",
    "dirt": "forest_ground_04",
    "rock": "rock_boulder_dry",
    "sand": "coast_sand_01",
    "snow": "snow_02",
    "mud": "brown_mud_02",
    "gravel": "gravel_ground_01",
    "leaf_litter": "dry_decay_leaves",
    "needle_litter": "forrest_ground_03",
    "swamp_mud": "mud_forest",
    "dune_sand": "sand_02",
    "forest_moss": "forrest_ground_01",
    "beach_sand": "sand_02",
    "path_gravel": "gravel_floor_02",
    "packed_earth": "dirt_floor",
    "bark_mulch": "wood_chip_path",
}
# Sets whose colour is regraded to a measured albedo (linear-light mean,
# as sRGB): Sand 02 is a dark, grey beach sand, and dry desert sand is
# a warm golden tan; Forest Ground 03's needles are greyed, and a pine
# floor's are warm brown (Paul's notes, 2026-12-24; less red after the
# engine shots against his target, and darker, greyer soil brown after
# the round 7 shots, where it read as one even orange); Mud Forest read
# near black in a swamp, lifted to a wet olive brown (his next notes),
# then a little darker again with its pale grit toned down (the engine
# shots against his target, 2026-12-24: the bank read as pale gravel).
# Forest Ground 01's grass and needles are graded to a muted moss olive,
# the moss patches through a taiga's needles (Paul's target, 2026-12-24),
# and the needles darker and less red again after the round 10 "before"
# shots, where the floor between the trees read as pale salmon soil, then
# cooler still after the "after" ones (salmon in the sun), with the moss a
# little greener and lighter so its patches show against them, in the shade
# too.
GRADES = {
    "dune_sand": (198, 166, 126),
    # A sea beach's pale quartz sand (the coast sheet, 2026-12-25: the
    # Coast tool's beaches read as brown gravel with Coast Sand 01).
    "beach_sand": (204, 191, 168),
    "needle_litter": (80, 69, 58),
    "forest_moss": (84, 100, 42),
    "swamp_mud": (70, 56, 40),
    # A park path's gravel, its stones' grey-buff (the garden path photos,
    # 2026-12-30): Gravel Floor 02 as photographed (about 174, 170, 159)
    # reads near white in the sun.
    "path_gravel": (150, 146, 136),
    # Packed earth and bark mulch for footpaths: Dirt Floor's orange (183,
    # 140, 101) to a trodden grey-brown, Wood Chip Path's to a mulch's dark
    # brown (at 128, 110, 88 and 96, 72, 52 they read orange and rust red
    # in the sun, 2026-12-30).
    "packed_earth": (118, 107, 94),
    "bark_mulch": (80, 64, 51),
}
# Sets whose colour's fine contrast is kept to this share (in linear
# light, round each pixel's neighbourhood): Mud Forest's light grit and
# twigs read as gravel on a swamp bank.
SOFTEN = {"swamp_mud": 0.7}
# Sets whose colour's light and dark broader than its grain (wider than
# about 6 texels) is kept to this share, the grain itself left: the dune
# sand's broader dry and damp patches would line up where it
# repeats.
EVEN = {"dune_sand": 0.4, "beach_sand": 0.4}
# Sets whose colour is shaded by their own height, darker in the hollows
# and lighter on the rises, by this much (0 to 1): Aerial Beach 01's wind
# ripples are all in its height and normal maps, its colour nearly flat, so
# close up they read soft beside real sand (2026-12-24 engine shots against
# Paul's target). Only the fine relief is used, so the colour's broad
# patches stay flattened, and far off the mipmaps average it away, so the
# ripples don't stripe a distant dune.
# Forest Ground 03's needles too: flattened, the floor between the litter
# read smooth and even (the round 6 shots), so the gaps between its
# needles darken.
# The dune sand was Aerial Beach 01, wind ripples and all, shaded and
# steepened here (2026-12-24 rounds 8 to 10); the engine now draws ripples
# itself (a TerrainLayer's RippleStrength), so it was Aerial Beach 02, the
# same beach's flat sand: grain the drawn ripples lie on, no photographed
# ones at odds with them or repeating with the tile. Aerial Beach 02 left
# footprints and a patch of its own ripples that repeated with the tile
# (the round 10 ripple shots), so it's Poly Haven's Sand 02, plain sand
# with its relief kept to the grain (GRAIN_ONLY).
TROUGHS = {"needle_litter": 0.4}
# Sets whose relief (height, normal map and ambient occlusion) is made from
# their colour's grain, finer than about this many texels, not their own
# relief maps: Sand 02's are pressed with footprints (its colour isn't).
GRAIN_ONLY = {"dune_sand": 3.0, "beach_sand": 3.0}
# Sets whose normal map's slopes are scaled by this factor (above 1
# steepened, below flattened).
STEEPEN = {}
# Sets whose relief (troughs and normal slopes) is broken up by this much,
# 0 to 1: it fades in and out in patches a sixth of the map across.
BREAK = {}
# Sets whose striking features are evened out across the map, in all its
# maps alike: (width in texels, share of broad light and dark kept, how far
# local contrast is drawn to the map's average, 0 to 1). Rock Boulder Dry
# has one dark, deeply cracked cluster a third of the map across; however
# the engine moves and turns its hexagons it came back once a copy, so a
# cliff or a road cut read as tiled from 15 or 20 m (Paul, 2026-12-25).
# Its colour, height and occlusion keep a third of their broad light and
# dark, their detail's contrast evened round 32 texels; the normal map's
# broad tilt likewise, its slopes evened by how steep they are round each
# texel, so the cluster doesn't come back in a low sun either. Dirt, Mud,
# Swamp Mud, Gravel and Sand showed the same once-a-copy patches, fainter,
# tiled 8 by 8 under a low sun. Not Snow: evened as well as its tracks
# filled (MARKS), it read as a plain sheet at midday (round 3 on the PC).
BREAK_UP = {
    name: (32.0, 0.35, 0.9)
    for name in ("rock", "dirt", "mud", "swamp_mud", "gravel", "sand", "packed_earth")
}
# Sets whose few striking marks are filled in with the ground from
# elsewhere in the map, in all its maps alike: how far (in standard
# deviations) a texel's steepness and darkness stand out before it counts
# as a mark. Snow 02 is crossed by a dozen sharp tracks and lumps, the
# same in every copy, that read as a printed grid under a low sun.
MARKS = {"snow": 2.0}
# Sets whose surface is drawn out after that: (width in texels of what
# counts as grain, the grain's colour contrast times, its normal slopes
# times, then the soft swells between that and 40 texels: their colour
# contrast times, their tilt times). With its tracks filled Snow lost half
# its contrast and read as a plain sheet at midday from 20 m (round 3 on
# the PC); this gives back about the light and dark the photo had, in
# grain up close and soft swells from further off, without the tracks.
GRAIN_UP = {"snow": (6.0, 1.8, 1.15, 3.0, 2.0)}
# Spots painted over, in all of a set's maps alike, with the ground from
# elsewhere in the map: ((centre x, y), (half width, half height), (where
# from, as an offset)), in texels of the 1024 map. Rock Boulder Dry's photo
# has a blurred dark streak with a row of light dashes across its right
# edge, a third of the way down: tiled, it lined up in rows.
# Forest Ground 04 (Dirt) has one big lump of clay low in the middle,
# Coast Sand 01 a pale scuff top right and a dark hollow bottom left, and
# Gravel Ground 01 a ring of stones top right and an arc below the middle.
PATCHES = {
    "rock": [((950, 314), (210, 46), (0, 160))],
    "dirt": [((635, 820), (100, 130), (-400, -470))],
    "sand": [((975, 170), (125, 110), (-80, 360)), ((95, 815), (115, 115), (-240, -280))],
    "gravel": [((940, 250), (85, 90), (440, -40)), ((545, 705), (60, 75), (-120, 480))],
}
# Poly Haven's file kinds -> the suffix of the file it names.
# Sets whose normal map is levelled a second time: Gravel Floor 02's
# stones are steep, so taking out its lean and renormalising leaves it
# leaning 0.03 still.
LEVEL_AGAIN = {"path_gravel"}
KINDS = {"Diffuse": "diff", "nor_gl": "nor_gl", "Rough": "rough", "AO": "ao", "Displacement": "disp"}
SIZE = 1024
AGENT = {"User-Agent": "axcenity-terrain-bake/1.0"}
# How much of a colour map's broad light and dark patches (wider than about
# a sixteenth of the map) is taken out, 0 to 1: left in, they line up as a grid
# of stripes where the map repeats across a field. The engine's own
# variation (MacroVariation, AntiTiling) puts patches back that don't repeat.
FLATTEN = 0.9
# Sets whose normal map Poly Haven stores sRGB-encoded: Gravel Ground 01's
# averages about (184, 183, 244), not (128, 128, 250), so read as it is
# every stone leans 0.44 toward one corner. It is decoded to linear first.
SRGB_NORMALS = {"gravel_ground_01"}


def fetch(folder: Path, names: list[str]) -> None:
    for name, set_id in SETS.items():
        if names and name not in names:
            continue
        request = urllib.request.Request(f"https://api.polyhaven.com/files/{set_id}", headers=AGENT)
        files = json.load(urllib.request.urlopen(request))
        for kind, suffix in KINDS.items():
            url = files[kind]["1k"]["jpg"]["url"]
            target = folder / f"{set_id}_{suffix}_1k.jpg"
            if not target.exists():
                data = urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()
                target.write_bytes(data)


def load(folder: Path, set_id: str, suffix: str, mode: str) -> Image.Image:
    image = Image.open(folder / f"{set_id}_{suffix}_1k.jpg").convert(mode)
    image = image.resize((SIZE, SIZE), Image.LANCZOS) if image.size != (SIZE, SIZE) else image
    return levelled(image, set_id in SRGB_NORMALS) if suffix == "nor_gl" else image


def levelled(normal: Image.Image, srgb: bool) -> Image.Image:
    """`normal` (an OpenGL normal map; `srgb` if it was stored sRGB-encoded)
    with its average tilt taken out, renormalised. The engine turns each
    hexagon of a ground's anti-tiling a quarter turn its own way, so a map
    that leans as a whole lights one hexagon and shades the next: a
    honeycomb across the field (Paul's first road, 2026-12-24, on Gravel)."""
    values = np.asarray(normal, dtype=np.float32) / 255.0
    if srgb:
        values = np.where(values <= 0.04045, values / 12.92, ((values + 0.055) / 1.055) ** 2.4)
    n = values * 2.0 - 1.0
    n[..., :2] -= n[..., :2].reshape(-1, 2).mean(0)
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-4)
    return Image.fromarray(np.clip((n + 1.0) * 127.5 + 0.5, 0, 255).astype(np.uint8), "RGB")


def flattened(image: Image.Image) -> Image.Image:
    """`image` with its broad patches taken out (FLATTEN), each channel in
    linear light, its average kept. The blur wraps round, as the map does."""
    srgb = np.asarray(image, dtype=np.float32) / 255.0
    linear = np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)
    f = np.fft.fftfreq(SIZE)
    sigma = SIZE / 16.0
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    blur = lambda values: np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))
    flat = np.empty_like(linear)
    for channel in range(3):
        values = linear[..., channel]
        patches = np.maximum(blur(values), 1e-4)
        flat[..., channel] = values * (values.mean() / patches) ** FLATTEN
    flat = np.clip(flat, 0.0, 1.0)
    out = np.where(flat <= 0.0031308, flat * 12.92, 1.055 * flat ** (1 / 2.4) - 0.055)
    return Image.fromarray(np.clip(out * 255.0 + 0.5, 0, 255).astype(np.uint8), "RGB")


def graded(image: Image.Image, mean_srgb) -> Image.Image:
    """`image` scaled in linear light, each channel, so its mean is
    `mean_srgb`."""
    srgb = np.asarray(image, dtype=np.float32) / 255.0
    linear = np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)
    target = np.asarray(mean_srgb, dtype=np.float32) / 255.0
    target = np.where(target <= 0.04045, target / 12.92, ((target + 0.055) / 1.055) ** 2.4)
    linear = np.clip(linear * (target / np.maximum(linear.reshape(-1, 3).mean(0), 1e-4)), 0.0, 1.0)
    out = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
    return Image.fromarray(np.clip(out * 255.0 + 0.5, 0, 255).astype(np.uint8), "RGB")


def shaded(image: Image.Image, height: Image.Image, amount) -> Image.Image:
    """`image` darkened in `height`'s fine hollows and lightened on its
    rises by up to `amount` (in linear light; a number, or a mask the
    map's size). The blur wraps round."""
    h = np.asarray(height, dtype=np.float32) / 255.0
    f = np.fft.fftfreq(SIZE)
    sigma = SIZE / 48.0
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    detail = h - np.real(np.fft.ifft2(np.fft.fft2(h) * kernel))
    detail = np.clip(detail / max(detail.std() * 2.0, 1e-4), -1.0, 1.0)
    srgb = np.asarray(image, dtype=np.float32) / 255.0
    linear = np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)
    linear = np.clip(linear * (1.0 + amount * detail)[..., None], 0.0, 1.0)
    out = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
    return Image.fromarray(np.clip(out * 255.0 + 0.5, 0, 255).astype(np.uint8), "RGB")


def softened(image: Image.Image, keep: float) -> Image.Image:
    """`image` with its detail finer than about a 48th of the map kept to
    `keep` of its strength, in linear light. The blur wraps round."""
    srgb = np.asarray(image, dtype=np.float32) / 255.0
    linear = np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)
    f = np.fft.fftfreq(SIZE)
    sigma = SIZE / 48.0
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    for channel in range(3):
        values = linear[..., channel]
        local = np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))
        linear[..., channel] = local + (values - local) * keep
    linear = np.clip(linear, 0.0, 1.0)
    out = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
    return Image.fromarray(np.clip(out * 255.0 + 0.5, 0, 255).astype(np.uint8), "RGB")


def evened(image: Image.Image, keep: float) -> Image.Image:
    """`image` with its light and dark broader than about 6 texels kept to
    `keep` of their strength round its mean, its finer grain left, in
    linear light. The blur wraps round."""
    srgb = np.asarray(image, dtype=np.float32) / 255.0
    linear = np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)
    f = np.fft.fftfreq(SIZE)
    kernel = np.exp(-2.0 * (np.pi * 6.0) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    for channel in range(3):
        values = linear[..., channel]
        local = np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))
        linear[..., channel] = values.mean() + (local - values.mean()) * keep + (values - local)
    linear = np.clip(linear, 0.0, 1.0)
    out = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
    return Image.fromarray(np.clip(out * 255.0 + 0.5, 0, 255).astype(np.uint8), "RGB")


def blurred(values: np.ndarray, sigma: float) -> np.ndarray:
    """`values` (one channel) blurred `sigma` texels wide. Wraps round."""
    f = np.fft.fftfreq(values.shape[0])
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))


def evened_detail(values: np.ndarray, sigma: float, keep: float, power: float, spread=None):
    """`values` (one channel) with its light and dark broader than `sigma`
    texels kept to `keep` round its mean, and its finer detail's contrast
    scaled toward the map's average by `power` (`spread`: the detail's own
    spread round each texel, or one to follow). Gives it and the spread."""
    local = blurred(values, sigma)
    detail = values - local
    if spread is None:
        spread = np.sqrt(np.maximum(blurred(detail * detail, sigma), 1e-8))
    gain = (spread.mean() / spread) ** power
    return values.mean() + (local - values.mean()) * keep + detail * gain, spread


def broken_up(color: Image.Image, normal: Image.Image, packed: Image.Image, settings):
    """The three maps with their striking features evened out (BREAK_UP)."""
    sigma, keep, power = settings
    weights = np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    srgb = np.asarray(color, dtype=np.float32) / 255.0
    linear = np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)
    _, spread = evened_detail(linear @ weights, sigma, 1.0, 0.0)
    for channel in range(3):
        linear[..., channel], _ = evened_detail(linear[..., channel], sigma, keep, power, spread)
    linear = np.clip(linear, 0.0, 1.0)
    out = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
    color = Image.fromarray(np.clip(out * 255.0 + 0.5, 0, 255).astype(np.uint8), "RGB")
    maps = np.asarray(packed, dtype=np.float32) / 255.0
    height, _ = evened_detail(maps[..., 0], sigma, keep, 0.0)
    height, _ = evened_detail(height, sigma, 1.0, power)
    ao, _ = evened_detail(maps[..., 2], sigma, keep, power)
    maps = np.stack([height, maps[..., 1], ao], -1)
    packed = Image.fromarray(np.clip(maps * 255.0 + 0.5, 0, 255).astype(np.uint8), "RGB")
    n = np.asarray(normal, dtype=np.float32) / 127.5 - 1.0
    for channel in range(2):
        n[..., channel], _ = evened_detail(n[..., channel], sigma, keep, 0.0)
    steepness = np.sqrt(np.maximum(blurred(n[..., 0] ** 2 + n[..., 1] ** 2, sigma), 1e-8))
    n[..., :2] *= ((steepness.mean() / steepness) ** power)[..., None]
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-4)
    normal = Image.fromarray(np.clip((n + 1.0) * 127.5 + 0.5, 0, 255).astype(np.uint8), "RGB")
    return color, normal, packed


def patched(image: Image.Image, patches) -> Image.Image:
    """`image` with each patch (PATCHES) blended in from its offset, its
    edge feathered. Wraps round, as the map tiles."""
    values = np.asarray(image, dtype=np.float32)
    size = values.shape[0]
    y, x = np.mgrid[0:size, 0:size].astype(np.float32)
    for (cx, cy), (rx, ry), (dx, dy) in patches:
        ox = (x - cx + size / 2) % size - size / 2
        oy = (y - cy + size / 2) % size - size / 2
        reach = np.clip(1.0 - (ox / rx) ** 2 - (oy / ry) ** 2, 0.0, 1.0)
        weight = (reach * reach * (3.0 - 2.0 * reach))[..., None]
        moved = np.roll(values, (-dy, -dx), axis=(0, 1))
        values = values + (moved - values) * weight
    return Image.fromarray(np.clip(values + 0.5, 0, 255).astype(np.uint8), "RGB")


def marks_filled(color: Image.Image, normal: Image.Image, packed: Image.Image, threshold: float):
    """The three maps with the texels whose steepness and darkness stand
    `threshold` standard deviations out (MARKS), and a few texels round
    them, blended over from a third or two thirds of the map away: from
    whichever of those places has fewest marks round it."""
    c, p = (np.asarray(image, dtype=np.float32) for image in (color, packed))
    n = np.asarray(normal, dtype=np.float32) / 127.5 - 1.0
    steep = np.sqrt(np.maximum(blurred(n[..., 0] ** 2 + n[..., 1] ** 2, 3.0), 0.0))
    lum = c @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    dark = np.maximum(blurred(lum, 24.0) - blurred(lum, 1.5), 0.0)
    score = (steep - np.median(steep)) / steep.std() + dark / dark.std()
    mask = np.clip(blurred(np.clip(score - threshold, 0.0, 1.0), 4.0) * 4.0, 0.0, 1.0)
    size = mask.shape[0]
    third = [0, size // 3, 2 * size // 3]
    shifts = [(dy, dx) for dy in third for dx in third if (dy, dx) != (0, 0)]
    nearby = np.stack([blurred(np.roll(mask, (-dy, -dx), (0, 1)), 20.0) for dy, dx in shifts])
    choice = nearby.argmin(0)

    def fill(values):
        out = values.copy()
        for index, (dy, dx) in enumerate(shifts):
            moved = np.roll(values, (-dy, -dx), (0, 1))
            out = np.where((choice == index)[..., None], values + (moved - values) * mask[..., None], out)
        return out

    to_image = lambda values: Image.fromarray(np.clip(values + 0.5, 0, 255).astype(np.uint8), "RGB")
    n = fill(n)
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-4)
    return to_image(fill(c)), to_image((n + 1.0) * 127.5), to_image(fill(p))


def grain_drawn_out(color: Image.Image, normal: Image.Image, settings):
    """`color` and `normal` with their grain and soft swells drawn out
    (GRAIN_UP)."""
    sigma, gain, slopes, swells, tilt = settings
    swell = 40.0
    values = np.asarray(color, dtype=np.float32)
    for channel in range(3):
        local = blurred(values[..., channel], sigma)
        broad = blurred(values[..., channel], swell)
        values[..., channel] = broad + (local - broad) * swells + (values[..., channel] - local) * gain
    color = Image.fromarray(np.clip(values + 0.5, 0, 255).astype(np.uint8), "RGB")
    n = np.asarray(normal, dtype=np.float32) / 127.5 - 1.0
    for channel in range(2):
        local = blurred(n[..., channel], sigma)
        broad = blurred(n[..., channel], swell)
        n[..., channel] = broad + (local - broad) * tilt + (n[..., channel] - local) * slopes
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-4)
    normal = Image.fromarray(np.clip((n + 1.0) * 127.5 + 0.5, 0, 255).astype(np.uint8), "RGB")
    return color, normal


def high_passed(values: np.ndarray, sigma: float) -> np.ndarray:
    """`values` (one channel) less its blur `sigma` texels wide, round its
    mean: only what's finer is left. The blur wraps round."""
    f = np.fft.fftfreq(SIZE)
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return values - np.real(np.fft.ifft2(np.fft.fft2(values) * kernel)) + values.mean()


def grain_relief(color: Image.Image, sigma: float):
    """Height, normal map (OpenGL style) and ambient occlusion made from
    `color`'s grain finer than `sigma` texels: lighter grains stand a
    little proud, darker ones sit in the gaps."""
    luma = np.asarray(color.convert("L"), dtype=np.float32) / 255.0
    grain = high_passed(luma, sigma) - luma.mean()
    grain /= max(grain.std() * 3.0, 1e-4)
    grain = np.clip(grain, -1.0, 1.0)
    height = Image.fromarray(np.clip(128.0 + grain * 24.0 + 0.5, 0, 255).astype(np.uint8), "L")
    # Slopes across a texel, wrapping round: about 8 degrees at most.
    dx = (np.roll(grain, -1, axis=1) - np.roll(grain, 1, axis=1)) * 0.07
    dy = (np.roll(grain, -1, axis=0) - np.roll(grain, 1, axis=0)) * 0.07
    n = np.stack([-dx, dy, np.ones_like(grain)], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    normal = Image.fromarray(np.clip((n + 1.0) * 127.5 + 0.5, 0, 255).astype(np.uint8), "RGB")
    ao = Image.fromarray(np.clip(240.0 + np.minimum(grain, 0.0) * 30.0 + 0.5, 0, 255).astype(np.uint8), "L")
    return height, normal, ao


def patches(amount: float, seed: int = 7) -> np.ndarray:
    """A wrapping mask, 1 - `amount` to 1, that rises and falls in soft
    patches about a sixth of the map across."""
    rng = np.random.default_rng(seed)
    f = np.fft.fftfreq(SIZE)
    sigma = SIZE / 24.0
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    noise = np.real(np.fft.ifft2(np.fft.fft2(rng.standard_normal((SIZE, SIZE))) * kernel))
    noise = np.clip(0.5 + noise / max(noise.std() * 3.0, 1e-6), 0.0, 1.0)
    return (1.0 - amount + amount * noise).astype(np.float32)


def steepened(normal: Image.Image, factor) -> Image.Image:
    """`normal` (a tangent-space map, OpenGL style) with its slopes times
    `factor` (a number, or a mask the map's size), renormalised."""
    n = np.asarray(normal, dtype=np.float32) / 127.5 - 1.0
    n[..., :2] *= np.asarray(factor, dtype=np.float32)[..., None] if np.ndim(factor) else factor
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-4)
    return Image.fromarray(np.clip((n + 1.0) * 127.5 + 0.5, 0, 255).astype(np.uint8), "RGB")


def bake(folder: Path, out: Path, names: list[str]) -> None:
    for name, set_id in SETS.items():
        if names and name not in names:
            continue
        color = flattened(load(folder, set_id, "diff", "RGB"))
        relief = patches(BREAK[name]) if name in BREAK else 1.0
        if name in TROUGHS:
            color = shaded(color, load(folder, set_id, "disp", "L"), TROUGHS[name] * relief)
        if name in SOFTEN:
            color = softened(color, SOFTEN[name])
        if name in EVEN:
            color = evened(color, EVEN[name])
        if name in GRADES:
            color = graded(color, GRADES[name])
        normal = load(folder, set_id, "nor_gl", "RGB")
        height = load(folder, set_id, "disp", "L")
        ao = load(folder, set_id, "ao", "L")
        if name in GRAIN_ONLY:
            height, normal, ao = grain_relief(color, GRAIN_ONLY[name])
        if name in STEEPEN:
            normal = steepened(normal, STEEPEN[name] * relief)
        packed = Image.merge("RGB", (height, load(folder, set_id, "rough", "L"), ao))
        if name in BREAK_UP:
            color, normal, packed = broken_up(color, normal, packed, BREAK_UP[name])
        if name in MARKS:
            color, normal, packed = marks_filled(color, normal, packed, MARKS[name])
        if name in GRAIN_UP:
            color, normal = grain_drawn_out(color, normal, GRAIN_UP[name])
        if name in PATCHES:
            color, normal, packed = (patched(image, PATCHES[name]) for image in (color, normal, packed))
        if name in BREAK_UP or name in MARKS or name in GRAIN_UP or name in PATCHES or name in LEVEL_AGAIN:
            normal = levelled(normal, False)
        color.save(out / f"{name}_color.jpg", quality=90)
        normal.save(out / f"{name}_normal.jpg", quality=92)
        packed.save(out / f"{name}_height_rough_ao.jpg", quality=92)


def main() -> None:
    args = [arg for arg in sys.argv[1:] if arg != "--fetch"]
    if not args:
        sys.exit(__doc__)
    folder, names = Path(args[0]), args[1:]
    folder.mkdir(parents=True, exist_ok=True)
    if "--fetch" in sys.argv:
        fetch(folder, names)
    bake(folder, Path(__file__).resolve().parent, names)


if __name__ == "__main__":
    main()
