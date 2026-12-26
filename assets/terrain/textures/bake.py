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
# Poly Haven's file kinds -> the suffix of the file it names.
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
        color.save(out / f"{name}_color.jpg", quality=90)
        normal = load(folder, set_id, "nor_gl", "RGB")
        height = load(folder, set_id, "disp", "L")
        ao = load(folder, set_id, "ao", "L")
        if name in GRAIN_ONLY:
            height, normal, ao = grain_relief(color, GRAIN_ONLY[name])
        if name in STEEPEN:
            normal = steepened(normal, STEEPEN[name] * relief)
        normal.save(out / f"{name}_normal.jpg", quality=92)
        packed = Image.merge("RGB", (height, load(folder, set_id, "rough", "L"), ao))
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
