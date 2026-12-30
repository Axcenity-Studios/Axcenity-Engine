#!/usr/bin/env python3
"""Makes the photographed track ballast a TerrainPath's railway is laid in
(see README.md) from ambientCG's Rocks 006 (CC0): angular crushed stone a
few centimetres across. It writes three 1024 x 1024 JPEGs:

  ballast_color.jpg     the colour (sRGB): the photo's brown and tan
                        stones drawn most of the way to grey, as granite
                        ballast is, its broad light and dark patches taken
                        out (they show as a grid where the map repeats)
  ballast_normal.jpg    the OpenGL normal map
  ballast_rough_ao.jpg  roughness in red, ambient occlusion in green

    python3 -I assets/rail/textures/bake.py [--fetch] <download folder>

The download folder holds the set's 1K JPEGs as ambientCG names them
(Rocks006_1K-JPG_Color.jpg, _NormalGL, _Roughness, _AmbientOcclusion);
with --fetch it downloads them there first. After a change, rerun
`python3 scripts/asset-credits.py`.
"""

import io
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image

SET = "Rocks006"
MAPS = ["Color", "NormalGL", "Roughness", "AmbientOcclusion"]
SIZE = 1024
AGENT = {"User-Agent": "axcenity-rail-bake/1.0"}
# How much of each stone's own colour is kept (0 grey, 1 the photo's):
# under half, so the bed reads grey-brown with the odd stone warmer or
# cooler, as a weathered granite bed does.
SATURATION = 0.45
# The average brightness (sRGB) the colour is brought to: weathered grey
# granite ballast, lighter than the asphalt beside a level crossing.
BRIGHT = 0.47
# Warm: the soil dust and the brown off the wheels and brakes a line's
# stones wear after their first years.
TINT = (1.0, 0.955, 0.89)


def fetch(folder: Path) -> None:
    wanted = [folder / f"{SET}_1K-JPG_{name}.jpg" for name in MAPS]
    if all(path.exists() for path in wanted):
        return
    url = f"https://ambientcg.com/get?file={SET}_1K-JPG.zip"
    data = urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()
    archive = zipfile.ZipFile(io.BytesIO(data))
    for path in wanted:
        path.write_bytes(archive.read(path.name))


def load(path: Path) -> np.ndarray:
    image = Image.open(path).convert("RGB").resize((SIZE, SIZE), Image.LANCZOS)
    return np.asarray(image, dtype=np.float32) / 255.0


def broad(values: np.ndarray) -> np.ndarray:
    """`values` blurred over about a sixth of the map, wrapping round."""
    f = np.fft.fftfreq(values.shape[0])
    sigma = values.shape[0] / 6.0
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))


def save(values: np.ndarray, path: Path) -> None:
    pixels = np.clip(values * 255.0 + 0.5, 0, 255).astype(np.uint8)
    Image.fromarray(pixels, "RGB").save(path, quality=92)


def main() -> None:
    args = sys.argv[1:]
    folder = Path(args[-1])
    out = Path(__file__).resolve().parent
    if "--fetch" in args:
        folder.mkdir(parents=True, exist_ok=True)
        fetch(folder)
    at = lambda name: folder / f"{SET}_1K-JPG_{name}.jpg"  # noqa: E731
    color = load(at("Color"))
    lum = color.mean(axis=-1, keepdims=True)
    color = lum + (color - lum) * SATURATION
    lum = color.mean(axis=-1)
    color *= ((lum.mean() / np.maximum(broad(lum), 1e-4)) ** 0.8)[..., None]
    color *= BRIGHT / color.mean()
    color *= np.asarray(TINT, dtype=np.float32)
    save(color, out / "ballast_color.jpg")
    save(load(at("NormalGL")), out / "ballast_normal.jpg")
    rough = load(at("Roughness")).mean(axis=-1)
    occlusion = load(at("AmbientOcclusion")).mean(axis=-1)
    save(np.stack([rough, occlusion, np.zeros_like(rough)], axis=-1), out / "ballast_rough_ao.jpg")


if __name__ == "__main__":
    main()
