#!/usr/bin/env python3
"""Makes the stone and moss photo maps the debris generator bakes each rock's
own textures from (see README.md), from Poly Haven's CC0 sets. For each set it
writes three 1024 x 1024 JPEGs, packed as the terrain's ground maps are:

  <name>_color.jpg              the colour map (sRGB)
  <name>_normal.jpg             the OpenGL normal map
  <name>_height_rough_ao.jpg    height in red, roughness in green, ambient
                                occlusion in blue (linear)

    python3 assets/debris/textures/bake.py [--fetch] <download folder>

The download folder holds each set's 1k JPEGs as Poly Haven names them
(<set>_diff_1k.jpg, <set>_nor_gl_1k.jpg, <set>_rough_1k.jpg, <set>_ao_1k.jpg,
<set>_disp_1k.jpg); with --fetch it downloads them there first.

Sand and snow aren't here: the generator uses the terrain's own maps
(assets/terrain/textures), so a sandy rock matches the sand it lies on.
"""

import json
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

# Our name -> Poly Haven set.
SETS = {
    "granite": "rock_3",
    "lichen": "mossy_rock",
    "sandstone": "sandstone_cracks",
    "basalt": "dark_rock_02",
    "riverstone": "rock_surface",
    "moss": "moss_wood",
}
# Poly Haven's file kinds -> the suffix of the file it names.
KINDS = {"Diffuse": "diff", "nor_gl": "nor_gl", "Rough": "rough", "AO": "ao", "Displacement": "disp"}
SIZE = 1024
AGENT = {"User-Agent": "axcenity-debris-bake/1.0"}
# How much of a colour map's broad light and dark patches is taken out, 0 to
# 1. Less than the ground's (0.9): a rock shows a tile or two, so broad
# patches read as the stone's own mottling rather than a repeating grid.
FLATTEN = 0.6


def fetch(folder: Path) -> None:
    for set_id in SETS.values():
        request = urllib.request.Request(f"https://api.polyhaven.com/files/{set_id}", headers=AGENT)
        files = json.load(urllib.request.urlopen(request))
        for kind, suffix in KINDS.items():
            if kind not in files:
                continue
            url = files[kind]["1k"]["jpg"]["url"]
            target = folder / f"{set_id}_{suffix}_1k.jpg"
            if not target.exists():
                data = urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()
                target.write_bytes(data)


def load(folder: Path, set_id: str, suffix: str, mode: str, fallback: int = 128) -> Image.Image:
    path = folder / f"{set_id}_{suffix}_1k.jpg"
    if not path.exists():
        return Image.new(mode, (SIZE, SIZE), fallback)
    image = Image.open(path).convert(mode)
    return image.resize((SIZE, SIZE), Image.LANCZOS) if image.size != (SIZE, SIZE) else image


def to_linear(srgb: np.ndarray) -> np.ndarray:
    return np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)


def to_srgb(linear: np.ndarray) -> np.ndarray:
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def flattened(image: Image.Image) -> Image.Image:
    """`image` with its broad patches mostly taken out (FLATTEN), each channel
    in linear light, its average kept. The blur wraps round, as the map does."""
    linear = to_linear(np.asarray(image, dtype=np.float32) / 255.0)
    f = np.fft.fftfreq(SIZE)
    sigma = SIZE / 16.0
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    blur = lambda values: np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))
    flat = np.empty_like(linear)
    for channel in range(3):
        values = linear[..., channel]
        patches = np.maximum(blur(values), 1e-4)
        flat[..., channel] = values * (values.mean() / patches) ** FLATTEN
    out = to_srgb(flat)
    return Image.fromarray(np.clip(out * 255.0 + 0.5, 0, 255).astype(np.uint8), "RGB")


def crack_mask(color: Image.Image) -> np.ndarray:
    """The moss set is moss on planks: where the dark gaps between the
    planks are (0 to 1, soft-edged), to fill with the moss beside them so it
    covers a rock as moss alone."""
    luma = np.asarray(color, dtype=np.float32).mean(axis=2)
    around = np.asarray(color.convert("L").filter(ImageFilter.MedianFilter(15)), dtype=np.float32)
    dark = luma < around * 0.75
    mask = Image.fromarray((dark * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(7))
    return np.asarray(mask.filter(ImageFilter.GaussianBlur(2.0)), dtype=np.float32)[..., None] / 255.0


def filled(image: Image.Image, mask: np.ndarray) -> Image.Image:
    """`image` with the masked parts replaced by the median of what's round
    them."""
    pixels = np.asarray(image, dtype=np.float32)
    mode = image.mode
    around = np.asarray(image.filter(ImageFilter.MedianFilter(21)), dtype=np.float32)
    if pixels.ndim == 2:
        pixels, around = pixels[..., None], around[..., None]
    out = pixels * (1.0 - mask) + around * mask
    out = np.clip(out + 0.5, 0, 255).astype(np.uint8)
    return Image.fromarray(out[..., 0] if mode == "L" else out, mode)


def bake(folder: Path, out: Path) -> None:
    for name, set_id in SETS.items():
        color = load(folder, set_id, "diff", "RGB")
        mask = crack_mask(color) if name == "moss" else None
        fill = (lambda image: filled(image, mask)) if mask is not None else (lambda image: image)
        flattened(fill(color)).save(out / f"{name}_color.jpg", quality=90)
        normal = fill(load(folder, set_id, "nor_gl", "RGB"))
        normal.save(out / f"{name}_normal.jpg", quality=92)
        packed = Image.merge(
            "RGB",
            (
                fill(load(folder, set_id, "disp", "L")),
                fill(load(folder, set_id, "rough", "L", 200)),
                fill(load(folder, set_id, "ao", "L", 255)),
            ),
        )
        packed.save(out / f"{name}_height_rough_ao.jpg", quality=92)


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
