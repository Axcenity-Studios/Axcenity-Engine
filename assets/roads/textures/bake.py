#!/usr/bin/env python3
"""Makes the photographed asphalt a TerrainPath's road is drawn with (see
README.md) from Poly Haven's CC0 set Clean Asphalt. It writes three
1024 x 1024 JPEGs:

  asphalt_color.jpg     the colour (sRGB), with its broad light and dark
                        patches taken out (they show as a grid where the
                        map repeats)
  asphalt_normal.jpg    the OpenGL normal map
  asphalt_rough_ao.jpg  roughness in red, ambient occlusion in green

    python3 -I assets/roads/textures/bake.py [--fetch] <download folder>

The download folder holds the set's 1k JPEGs as Poly Haven names them
(clean_asphalt_diff_1k.jpg, _nor_gl_1k.jpg, _arm_1k.jpg); with --fetch it
downloads them there first. After a change, rerun
`python3 scripts/asset-credits.py`.
"""

import json
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image

SET = "clean_asphalt"
KINDS = {"Diffuse": "diff", "nor_gl": "nor_gl", "arm": "arm"}
SIZE = 1024
# How much of the photo's broad patches (wider than about a sixth of a
# map) is taken out, 0 to 1.
FLATTEN = 0.85
AGENT = {"User-Agent": "axcenity-road-bake/1.0"}


def fetch(folder: Path) -> None:
    request = urllib.request.Request(f"https://api.polyhaven.com/files/{SET}", headers=AGENT)
    files = json.load(urllib.request.urlopen(request))
    for kind, suffix in KINDS.items():
        target = folder / f"{SET}_{suffix}_1k.jpg"
        if not target.exists():
            url = files[kind]["1k"]["jpg"]["url"]
            target.write_bytes(urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read())


def load(folder: Path, suffix: str) -> np.ndarray:
    image = Image.open(folder / f"{SET}_{suffix}_1k.jpg").convert("RGB").resize((SIZE, SIZE), Image.LANCZOS)
    return np.asarray(image, dtype=np.float32) / 255.0


def broad(values: np.ndarray) -> np.ndarray:
    """`values` blurred over about a sixth of the map, wrapping round (FFT)."""
    sigma = values.shape[0] / 6.0
    f = np.fft.fftfreq(values.shape[0])
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))


def save(values: np.ndarray, path: Path) -> None:
    pixels = np.clip(values * 255.0 + 0.5, 0, 255).astype(np.uint8)
    Image.fromarray(pixels, "RGB").save(path, quality=92)


def main() -> None:
    args = sys.argv[1:]
    folder = Path(args[-1])
    if "--fetch" in args:
        folder.mkdir(parents=True, exist_ok=True)
        fetch(folder)
    out = Path(__file__).resolve().parent
    color = load(folder, "diff")
    lum = color.mean(axis=-1)
    patches = np.maximum(broad(lum), 1e-4)
    flat = color * ((lum.mean() / patches) ** FLATTEN)[..., None]
    save(flat, out / "asphalt_color.jpg")
    save(load(folder, "nor_gl"), out / "asphalt_normal.jpg")
    arm = load(folder, "arm")
    # glTF's packing is occlusion red, roughness green: ours is the other way.
    save(np.stack([arm[..., 1], arm[..., 0], np.zeros_like(lum)], axis=-1), out / "asphalt_rough_ao.jpg")


if __name__ == "__main__":
    main()
