#!/usr/bin/env python3
"""Makes the photographed surfaces a TerrainPath's road is drawn with (see
README.md) from CC0 sets: ambientCG's Asphalt 015 and Poly Haven's
Cobblestone Floor 03, and the bridges' concrete and weathering steel from
Poly Haven's Concrete Wall 008 and Rust Coarse 01. For each it writes three 1024 x 1024 JPEGs (here
for the asphalt):

  asphalt_color.jpg     the colour (sRGB), with its broad light and dark
                        patches taken out (they show as a grid where the
                        map repeats)
  asphalt_normal.jpg    the OpenGL normal map
  asphalt_rough_ao.jpg  roughness in red, ambient occlusion in green

    python3 -I assets/roads/textures/bake.py [--fetch] <download folder>

The download folder holds each set's 1K JPEGs as its site names them
(Asphalt015_1K-JPG_Color.jpg, _NormalGL, _Roughness, _Displacement from
ambientCG's zip; cobblestone_floor_03_diff_1k.jpg, _nor_gl_1k.jpg,
_arm_1k.jpg from Poly Haven); with --fetch it downloads them there first.
After a change, rerun `python3 scripts/asset-credits.py`.
"""

import io
import json
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts"))
import tile_evening  # noqa: E402

# Each surface's file prefix, where its set comes from, the set, how much
# of its photo's broad patches (wider than about a sixth of a map) is
# taken out, 0 to 1 (less for the stones, whose own light and dark is the
# look), the average brightness (sRGB, 0 to 1) its colour is brought
# to, or None to keep the photo's, and how much of its bright stones'
# contrast is kept, 0 to 1 (and of their glint, for a set whose roughness
# is made from its stones), and what its red, green and blue are each
# multiplied by (a tint, 1 to keep the photo's).
SETS = {
    # Fine, even stones and no cracks (the wear decals lay those), the
    # light, dusty mid-grey of an old town road (Paul's road sheet, its
    # wear decals panel: the photo's darker grey read bluish under the
    # sky, 2026-12-24), a touch warm. Its pale stones are toned down a
    # fifth: at full contrast they read as salt-and-pepper speckle up
    # close in a low sun (PC stills, 2026-12-24).
    "asphalt": ("ambientcg", "Asphalt015", 0.85, 0.37, 0.8, (1.0, 0.99, 0.97)),
    "cobblestone": ("polyhaven", "cobblestone_floor_03", 0.5, None, 1.0, (1.0, 1.0, 1.0)),
    # A bridge's cast concrete (piers, caps, girders, deck edges,
    # parapets, abutments): plywood form panels with their joints and tie
    # holes, greyed and with rain stains run down it (FINISHES).
    "bridge_concrete": ("polyhaven", "concrete_wall_008", 0.7, 0.55, 1.0, (1.0, 1.0, 1.0)),
    # Weathering steel's dark brown patina, on steel girders.
    "weathering_steel": ("polyhaven", "rust_coarse_01", 0.95, 0.25, 1.0, (1.0, 1.0, 1.0)),
}
# Finishing for a set after its patches are taken out: how much of its
# colour is kept (0 grey, 1 all), and how dark the rain stains running
# down it are at their darkest (0 none).
FINISHES = {
    "bridge_concrete": (0.35, 0.28),
    "weathering_steel": (0.6, 0.0),
}
# Sets whose once-a-copy features are evened out in all three maps
# (`scripts/tile_evening.py`): (width in texels, share of broad light and
# dark kept, how far the detail's contrast is drawn to its average).
# Tiled, the cobblestones' rows of darker stones came back as horizontal
# bands (2026-12-26).
EVEN = {"cobblestone": (32.0, 0.35, 0.5)}
POLY_HAVEN_KINDS = {"Diffuse": "diff", "nor_gl": "nor_gl", "arm": "arm"}
AMBIENT_CG_MAPS = ["Color", "NormalGL", "Displacement"]
SIZE = 1024
AGENT = {"User-Agent": "axcenity-road-bake/1.0"}


def get(url: str) -> bytes:
    return urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()


def fetch(folder: Path, source: str, set_name: str) -> None:
    if source == "ambientcg":
        wanted = [folder / f"{set_name}_1K-JPG_{map}.jpg" for map in AMBIENT_CG_MAPS]
        if all(path.exists() for path in wanted):
            return
        archive = zipfile.ZipFile(io.BytesIO(get(f"https://ambientcg.com/get?file={set_name}_1K-JPG.zip")))
        for path in wanted:
            path.write_bytes(archive.read(path.name))
        return
    files = json.loads(get(f"https://api.polyhaven.com/files/{set_name}"))
    for kind, suffix in POLY_HAVEN_KINDS.items():
        target = folder / f"{set_name}_{suffix}_1k.jpg"
        if not target.exists():
            target.write_bytes(get(files[kind]["1k"]["jpg"]["url"]))


def load(path: Path) -> np.ndarray:
    image = Image.open(path).convert("RGB").resize((SIZE, SIZE), Image.LANCZOS)
    return np.asarray(image, dtype=np.float32) / 255.0


def blurred(values: np.ndarray, sigma: float) -> np.ndarray:
    """`values` blurred `sigma` pixels, wrapping round (FFT)."""
    f = np.fft.fftfreq(values.shape[0])
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))


def broad(values: np.ndarray) -> np.ndarray:
    """`values` blurred over about a sixth of the map."""
    return blurred(values, values.shape[0] / 6.0)


def stains(size: int, seed: int) -> np.ndarray:
    """Rain stains, 0 to 1: three dozen narrow drips running down the map
    (its V), each its own width, length and darkness, darkest where it
    starts and fading as it runs, wandering a little sideways, wrapping
    round both ways. Many faint drips rather than a few broad ones: two
    broad dark streaks came back in the same place in every copy, beside
    the same form joint (2026-12-26)."""
    rng = np.random.default_rng(seed)
    out = np.zeros((size, size))
    along = np.arange(size, dtype=np.float64)
    for _ in range(36):
        x = rng.uniform(0.0, size)
        width = rng.uniform(3.0, 9.0)
        length = rng.uniform(0.12, 0.45) * size
        top = rng.uniform(0.0, size)
        dark = rng.uniform(0.15, 0.5)
        sway, turn = rng.uniform(30.0, 80.0), rng.uniform(0.0, 6.0)
        down = (along - top) % size
        fade = np.clip(1.0 - down / length, 0.0, 1.0) ** 1.5 * np.clip(down / 8.0, 0.0, 1.0)
        aside = (along - x + size / 2.0) % size - size / 2.0
        wander = 3.0 * np.sin(down / sway + turn)
        drip = np.exp(-0.5 * ((aside[None, :] - wander[:, None]) / width) ** 2)
        out = np.maximum(out, dark * fade[:, None] * drip)
    return out


def save(values: np.ndarray, path: Path) -> None:
    pixels = np.clip(values * 255.0 + 0.5, 0, 255).astype(np.uint8)
    Image.fromarray(pixels, "RGB").save(path, quality=92)


def maps(folder: Path, source: str, set_name: str, stones: float) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """The set's colour, OpenGL normal map, roughness and ambient occlusion."""
    if source == "ambientcg":
        at = lambda map: folder / f"{set_name}_1K-JPG_{map}.jpg"  # noqa: E731
        color = load(at("Color"))
        height = load(at("Displacement")).mean(axis=-1)
        # No occlusion map in the set: darker in the gaps between the
        # stones, below the height round them.
        cavity = np.clip((blurred(height, 6.0) - height) * 6.0, 0.0, 1.0)
        # Its roughness scan is striped, so it's made from the stones
        # instead: the binder matte, the stones' worn tops a little
        # smoother (they glint in a low sun), the gaps rougher still.
        lum = color.mean(axis=-1)
        stone = np.clip((lum - blurred(lum, 4.0)) * 8.0, 0.0, 1.0)
        rough = np.clip(0.86 - 0.22 * stones * stone + 0.1 * cavity, 0.0, 1.0)
        return color, load(at("NormalGL")), rough, 1.0 - 0.6 * cavity
    at = lambda suffix: folder / f"{set_name}_{suffix}_1k.jpg"  # noqa: E731
    arm = load(at("arm"))
    # glTF's packing is occlusion red, roughness green.
    return load(at("diff")), load(at("nor_gl")), arm[..., 1], arm[..., 0]


def bake(folder: Path, out: Path, prefix: str, source: str, set_name: str, flatten: float, bright, stones: float, tint) -> None:
    color, normal, rough, occlusion = maps(folder, source, set_name, stones)
    if prefix in EVEN:
        sigma, keep, power = EVEN[prefix]
        color = tile_evening.even_color(color, sigma, keep, power)
        normal = tile_evening.even_normal(normal, sigma, keep, power)
        occlusion = tile_evening.even_channel(occlusion, sigma, keep, power)
    lum = color.mean(axis=-1)
    patches = np.maximum(broad(lum), 1e-4)
    flat = color * ((lum.mean() / patches) ** flatten)[..., None]
    if stones < 1.0:
        # Each pixel brighter than its few-pixel surroundings (a pale
        # stone) is drawn that much nearer to them; the dark binder stays.
        lum = flat.mean(axis=-1)
        around = np.maximum(blurred(lum, 4.0), 1e-4)
        toned = np.where(lum > around, around + (lum - around) * stones, lum)
        flat *= (toned / np.maximum(lum, 1e-4))[..., None]
    if prefix in FINISHES:
        keep, stained = FINISHES[prefix]
        grey = flat.mean(axis=-1, keepdims=True)
        flat = grey + (flat - grey) * keep
        flat *= (1.0 - stained * stains(flat.shape[0], 7))[..., None]
    if bright is not None:
        flat *= bright / flat.mean()
    flat *= np.asarray(tint, dtype=np.float32)
    save(flat, out / f"{prefix}_color.jpg")
    save(normal, out / f"{prefix}_normal.jpg")
    save(np.stack([rough, occlusion, np.zeros_like(rough)], axis=-1), out / f"{prefix}_rough_ao.jpg")


def main() -> None:
    args = sys.argv[1:]
    folder = Path(args[-1])
    out = Path(__file__).resolve().parent
    for prefix, (source, set_name, flatten, bright, stones, tint) in SETS.items():
        if "--fetch" in args:
            folder.mkdir(parents=True, exist_ok=True)
            fetch(folder, source, set_name)
        bake(folder, out, prefix, source, set_name, flatten, bright, stones, tint)


if __name__ == "__main__":
    main()
