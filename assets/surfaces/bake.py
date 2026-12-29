#!/usr/bin/env python3
"""Makes the photographed looks of the built-in part materials (Wood,
WoodPlanks, Marble, Concrete, Brick, Fabric, Sand) from Poly Haven's CC0
sets (see README.md). For each it writes three 1024 x 1024 JPEGs:

  <name>_color.jpg     the pattern in grey (sRGB): the part's Color tints it,
                       so a material never changes a part's colour
  <name>_normal.jpg    the OpenGL normal map
  <name>_rough_ao.jpg  roughness in red (averaging ROUGH_MEAN, so the part's
                       Roughness sets it), ambient occlusion in green (linear)

One copy of a map covers a part's TileSize (8 units, about 2.2 m): a set
photographed smaller is repeated inside it (Brick twice, Fabric eight times
each way) so bricks and threads come out their real size.

The grey is the photo's brightness with its broad light and dark patches
taken out (they show as a grid where the map repeats) and its average set
to TARGET, so a part of any colour shows about that colour.

    python3 assets/surfaces/bake.py <download folder>

The download folder holds each set's 2k JPEGs as Poly Haven names them
(<set>_diff_2k.jpg, <set>_nor_gl_2k.jpg, <set>_arm_2k.jpg); with --fetch it
downloads them there first. After a change, rerun
`python3 scripts/asset-credits.py` and the scene crate's surface tests.
"""

import json
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
import tile_evening  # noqa: E402

# Our name -> (Poly Haven set, copies across one map, contrast: how far
# the grey strays from its average, as a share of it).
SETS = {
    "wood": ("oak_veneer_01", 1, 0.16),
    "wood_planks": ("wood_floor", 1, 0.2),
    "marble": ("marble_rock_02", 1, 0.1),
    "concrete": ("brushed_concrete", 1, 0.1),
    "brick": ("red_brick_03", 2, 0.24),
    "fabric": ("rough_linen", 8, 0.1),
    "sand": ("dense_sand", 1, 0.08),
}
# Poly Haven's file kinds -> the suffix of the file it names.
KINDS = {"Diffuse": "diff", "nor_gl": "nor_gl", "arm": "arm"}
SIZE = 1024
# The grey's average in linear light: 0.62 is about 0.81 in sRGB.
TARGET = 0.62
# How much of the photo's broad patches (wider than about a sixth of a
# map) is taken out, 0 to 1.
FLATTEN = 0.9
# The roughness map's average: the part's Roughness times about this.
ROUGH_MEAN = 0.9
# Sets whose once-a-copy features are evened out in all three maps
# (`tile_evening`): (width in texels, share of broad light and dark kept,
# how far the detail's contrast is drawn to its average). Tiled 8 by 8,
# Marble's dark vein clusters made a grid in a low sun and Wood's few
# pale streaks came back in every copy (2026-12-26).
EVEN = {"marble": (32.0, 0.35, 0.5), "wood": (32.0, 0.35, 0.5)}
# Sets of boards side by side, each board's own shade drawn to this share
# of its distance from the average, so the same pale board doesn't stand
# out in every copy: (boards across one map, share kept). The joints and
# each board's grain stay.
BOARDS = {"wood_planks": (9, 0.3)}
AGENT = {"User-Agent": "axcenity-surface-bake/1.0"}


def fetch(folder: Path) -> None:
    for set_id, _, _ in SETS.values():
        request = urllib.request.Request(f"https://api.polyhaven.com/files/{set_id}", headers=AGENT)
        files = json.load(urllib.request.urlopen(request))
        for kind, suffix in KINDS.items():
            url = files[kind]["2k"]["jpg"]["url"]
            target = folder / f"{set_id}_{suffix}_2k.jpg"
            if not target.exists():
                data = urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()
                target.write_bytes(data)


def load(folder: Path, set_id: str, suffix: str, copies: int) -> np.ndarray:
    """The map as floats 0 to 1, `copies` times across each way in SIZE."""
    image = Image.open(folder / f"{set_id}_{suffix}_2k.jpg").convert("RGB")
    one = SIZE // copies
    image = image.resize((one, one), Image.LANCZOS)
    return np.tile(np.asarray(image, dtype=np.float32) / 255.0, (copies, copies, 1))


def to_linear(srgb: np.ndarray) -> np.ndarray:
    return np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)


def to_srgb(linear: np.ndarray) -> np.ndarray:
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def broad(values: np.ndarray, copies: int) -> np.ndarray:
    """`values` blurred over about a sixth of one copy, wrapping round (FFT)."""
    size = values.shape[0]
    sigma = size / copies / 6.0
    f = np.fft.fftfreq(size)
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))


def grey(color: np.ndarray, copies: int, contrast: float) -> np.ndarray:
    lum = to_linear(color) @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    mean = lum.mean()
    patches = np.maximum(broad(lum, copies), 1e-4)
    flat = lum * (mean / patches) ** FLATTEN
    relative = flat / flat.mean() - 1.0
    return to_srgb(TARGET * (1.0 + relative * (contrast / max(relative.std(), 1e-4))))


def boards(size: int, across: int) -> np.ndarray:
    """A label per texel: which board it's on. The boards run up the map,
    `across` of them side by side, each with one end joint, so each is one
    board from joint to joint as the map tiles."""
    edges = [round(k * size / across) for k in range(across + 1)]
    labels = np.zeros((size, size), dtype=np.int64)
    for board in range(across):
        labels[:, edges[board] : edges[board + 1]] = board
    return labels


def save(values: np.ndarray, path: Path, mode: str) -> None:
    pixels = np.clip(values * 255.0 + 0.5, 0, 255).astype(np.uint8)
    Image.fromarray(pixels, mode).save(path, quality=92)


def bake(folder: Path, out: Path) -> None:
    for name, (set_id, copies, contrast) in SETS.items():
        color = grey(load(folder, set_id, "diff", copies), copies, contrast)
        normal = load(folder, set_id, "nor_gl", copies)
        arm = load(folder, set_id, "arm", copies)
        # glTF's packing: occlusion red, roughness green, metal blue.
        # The part's Roughness is the average: the map only varies it.
        rough = np.clip(arm[..., 1] * (ROUGH_MEAN / arm[..., 1].mean()), 0.0, 1.0)
        occlusion = arm[..., 0]
        if name in EVEN:
            sigma, keep, power = EVEN[name]
            color = tile_evening.even_color(color, sigma, keep, power)
            normal = tile_evening.even_normal(normal, sigma, keep, power)
            occlusion = tile_evening.even_channel(occlusion, sigma, keep, power)
        if name in BOARDS:
            across, keep = BOARDS[name]
            labels = boards(color.shape[0], across)
            color = to_srgb(tile_evening.regions_evened(to_linear(color), labels, keep))
        packed = np.stack([rough, occlusion, np.zeros_like(rough)], axis=-1)
        save(color, out / f"{name}_color.jpg", "L")
        save(normal, out / f"{name}_normal.jpg", "RGB")
        save(packed, out / f"{name}_rough_ao.jpg", "RGB")


def main() -> None:
    args = [arg for arg in sys.argv[1:] if arg != "--fetch"]
    if len(args) != 1:
        sys.exit(__doc__)
    folder = Path(args[0])
    folder.mkdir(parents=True, exist_ok=True)
    if "--fetch" in sys.argv:
        fetch(folder)
    bake(folder, Path(__file__).resolve().parent)


if __name__ == "__main__":
    main()
