#!/usr/bin/env python3
"""Makes the editor's architectural materials (floors first; trim and
doors, counters, and porch and site materials join them): baked from Poly
Haven's and ambientCG's CC0 photo sets, or drawn here (see README.md).

For each material it writes three 1024 x 1024 JPEGs, one copy of the
material covering the real size the editor's list gives it
(`crates/editor/src/app/architectural_materials.rs` `LIBRARY`, `size_m`):

  <name>_color.jpg     the material as it looks (sRGB); light, even ones
                       (carpet, vinyl, porcelain) are made to be tinted
  <name>_normal.jpg    the OpenGL normal map (green up)
  <name>_rough_ao.jpg  roughness in red, ambient occlusion in green, and
                       metalness in blue (linear)

    python3 -I assets/architecture/bake.py --fetch <empty download folder>

With --fetch it downloads each set's 1K JPEG maps into the folder first.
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

SIZE = 1024
AGENT = {"User-Agent": "axcenity-architecture-bake/1.0"}

# Our name -> (source "polyhaven:<id>" or "ambientcg:<id>", metres one copy
# covers, how much of its broad light and dark patches to take out, the
# colour it's brought to (linear RGB, or None to keep the photo's own), its
# average roughness, its metalness).
PHOTOS = {
    "light_oak_planks": ("polyhaven:laminate_floor_02", 1.7, 0.7, None, 0.55, 0.0),
    "dark_walnut_planks": ("ambientcg:WoodFloor064", 1.5, 0.7, (0.085, 0.048, 0.028), 0.45, 0.0),
    "herringbone_parquet": ("polyhaven:herringbone_parquet", 3.4, 0.6, None, 0.5, 0.0),
    "checkerboard_tile": ("ambientcg:Tiles074", 2.1, 0.8, None, 0.3, 0.0),
    "terracotta_tile": ("polyhaven:terracotta_floor_tiles", 2.08, 0.7, (0.36, 0.13, 0.06), 0.7, 0.0),
    "hexagon_mosaic": ("ambientcg:Tiles071", 0.45, 0.8, None, 0.25, 0.0),
    "travertine_slab": ("ambientcg:Travertine009", 1.2, 0.6, None, 0.55, 0.0),
    "low_pile_carpet": ("ambientcg:Carpet016", 1.7, 0.95, (0.62, 0.58, 0.52), 0.95, 0.0),
    "loop_carpet": ("ambientcg:Carpet015", 0.4, 0.95, (0.42, 0.40, 0.37), 0.95, 0.0),
    "garage_epoxy": ("polyhaven:garage_floor", 1.89, 0.95, (0.22, 0.23, 0.24), 0.22, 0.0),
    "vinyl_sheet": ("polyhaven:linoleum_brown", 2.0, 0.9, (0.62, 0.60, 0.56), 0.45, 0.0),
}
# Drawn here: name -> metres one copy covers.
DRAWN = {"large_porcelain_tile": 2.4, "polished_concrete": 2.0}


def set_id(source: str) -> str:
    return source.split(":", 1)[1]


def fetch(folder: Path) -> None:
    get = lambda url: urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()
    for source, *_ in PHOTOS.values():
        site, sid = source.split(":", 1)
        target = folder / sid
        if target.exists():
            continue
        target.mkdir(parents=True)
        if site == "ambientcg":
            data = get(f"https://ambientcg.com/get?file={sid}_1K-JPG.zip")
            with zipfile.ZipFile(io.BytesIO(data)) as archive:
                for member in archive.namelist():
                    if member.endswith(".jpg") and "/" not in member:
                        (target / member).write_bytes(archive.read(member))
        else:
            files = json.loads(get(f"https://api.polyhaven.com/files/{sid}"))
            for kind, name in [("Diffuse", "Color"), ("nor_gl", "NormalGL"), ("Rough", "Roughness"), ("AO", "AmbientOcclusion")]:
                if kind in files:
                    url = files[kind]["1k"]["jpg"]["url"]
                    (target / f"{sid}_1K-JPG_{name}.jpg").write_bytes(get(url))


def find(folder: Path, sid: str, kind: str) -> Path | None:
    found = sorted((folder / sid).glob(f"*_{kind}.jpg"))
    return found[0] if found else None


def read(path: Path, mode: str = "RGB") -> np.ndarray:
    image = Image.open(path).convert(mode)
    if image.size != (SIZE, SIZE):
        image = image.resize((SIZE, SIZE), Image.LANCZOS)
    return np.asarray(image, dtype=np.float32) / 255.0


def to_linear(srgb: np.ndarray) -> np.ndarray:
    return np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)


def to_srgb(linear: np.ndarray) -> np.ndarray:
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def broad(values: np.ndarray, width: float) -> np.ndarray:
    """`values` blurred over `width` pixels, wrapping round (FFT)."""
    sigma = width / 6.0
    f = np.fft.fftfreq(values.shape[0])
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))


LUMA = np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)


def evened(color: np.ndarray, flatten: float, target) -> np.ndarray:
    """The photo (sRGB) with its broad patches taken out, as linear RGB;
    brought to `target`'s colour if given, keeping its pattern."""
    linear = to_linear(color)
    lum = linear @ LUMA
    patches = np.maximum(broad(lum, SIZE / 2), 1e-4)
    linear = linear * ((lum.mean() / patches) ** flatten)[..., None]
    if target is None:
        return linear
    lum = linear @ LUMA
    return (lum / max(lum.mean(), 1e-4))[..., None] * np.array(target, dtype=np.float32)


def save(values: np.ndarray, path: Path) -> None:
    pixels = np.clip(values * 255.0 + 0.5, 0, 255).astype(np.uint8)
    Image.fromarray(pixels, "RGB").save(path, quality=90)


def packed(rough: np.ndarray, mean: float, ao: np.ndarray, metal: float) -> np.ndarray:
    """Roughness (varying round `mean`), occlusion and metalness, packed."""
    rough = np.clip(rough * (mean / max(rough.mean(), 1e-4)), 0.04, 1.0)
    return np.stack([rough, ao, np.full_like(rough, metal)], axis=-1)


def normals_of(height: np.ndarray, strength: float) -> np.ndarray:
    """An OpenGL normal map from a height map (rows from the top), wrapping."""
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / 2.0
    drow = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / 2.0
    n = np.stack([-dx * strength, drow * strength, np.ones_like(height)], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return (n + 1.0) / 2.0


def combined(base: np.ndarray, extra: np.ndarray) -> np.ndarray:
    """Two OpenGL normal maps (0 to 1) laid over each other."""
    a, b = base * 2 - 1, extra * 2 - 1
    n = np.stack([a[..., 0] + b[..., 0], a[..., 1] + b[..., 1], a[..., 2] * b[..., 2]], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return (n + 1.0) / 2.0


def noise(rng: np.random.Generator, width: float) -> np.ndarray:
    """Seamless smooth noise about `width` pixels across, -1 to 1."""
    values = broad(rng.standard_normal((SIZE, SIZE)).astype(np.float32), width)
    return values / max(np.abs(values).max(), 1e-6)


def joints(count: int, width_px: float) -> np.ndarray:
    """Height of a grid of `count` x `count` tiles over the map: 0 in the
    joints, rising to 1 over a rounded edge as wide again as the joint."""
    pos = (np.arange(SIZE, dtype=np.float32) + 0.5) * count / SIZE
    edge = np.abs(pos - np.round(pos)) * SIZE / count  # pixels to a joint
    one = np.clip((edge - width_px / 2) / max(width_px, 1.0), 0.0, 1.0)
    one = np.sin(one * np.pi / 2)
    return np.minimum(one[:, None], one[None, :])


def photo(name: str, folder: Path, out: Path) -> None:
    source, metres, flatten, target, rough_mean, metal = PHOTOS[name]
    sid = set_id(source)
    color = evened(read(find(folder, sid, "Color")), flatten, target)
    normal = read(find(folder, sid, "NormalGL"))
    rough = read(find(folder, sid, "Roughness"), "L")
    ao_path = find(folder, sid, "AmbientOcclusion")
    ao = read(ao_path, "L") if ao_path else np.ones((SIZE, SIZE), np.float32)
    if name == "travertine_slab":
        # Honed 0.6 m slabs (two each way over a copy) with fine grout.
        height = joints(2, SIZE / metres * 0.003)
        grout = height[..., None]
        color = color * (0.55 + 0.45 * grout) + np.array([0.30, 0.27, 0.22]) * 0.45 * (1 - grout)
        normal = combined(normal, normals_of(height, 4.0))
        ao = ao * (0.6 + 0.4 * height)
        rough = np.maximum(rough, 1 - height)
    if name == "garage_epoxy":
        # A seamless epoxy coat with flakes of white, grey and black in it.
        rng = np.random.default_rng(3)
        flakes = np.zeros((SIZE, SIZE, 3), np.float32)
        mask = np.zeros((SIZE, SIZE), np.float32)
        for _ in range(9000):
            y, x = rng.integers(0, SIZE, 2)
            r = int(rng.integers(1, 3))
            shade = rng.choice([0.75, 0.35, 0.05, 0.5]) * np.array([1.0, 1.0, 1.02])
            ys, xs = np.arange(y - r, y + r + 1) % SIZE, np.arange(x - r, x + r + 1) % SIZE
            flakes[np.ix_(ys, xs)] = shade
            mask[np.ix_(ys, xs)] = 1.0
        color = color * (1 - mask[..., None]) + flakes * mask[..., None]
        # The coat levels the slab's bumps out.
        normal = (normal - 0.5) * np.array([0.35, 0.35, 1.0]) + np.array([0.5, 0.5, 0.0])
        normal[..., 2] = 1.0
        n = normal * 2 - 1
        normal = (n / np.linalg.norm(n, axis=-1, keepdims=True) + 1) / 2
    save(to_srgb(color), out / f"{name}_color.jpg")
    save(normal, out / f"{name}_normal.jpg")
    save(packed(rough, rough_mean, ao, metal), out / f"{name}_rough_ao.jpg")


def large_porcelain_tile(out: Path) -> None:
    """Matte 0.6 m porcelain tiles, four each way over a copy, light warm
    grey with a faint stone mottle, each tile its own shade, 3 mm joints."""
    rng = np.random.default_rng(5)
    count, metres = 4, DRAWN["large_porcelain_tile"]
    mottle = 0.5 * noise(rng, 40.0) + 0.3 * noise(rng, 8.0) + 0.2 * noise(rng, 2.0)
    cell = (np.arange(SIZE) * count // SIZE)
    shades = rng.uniform(0.97, 1.03, (count, count))
    shade = shades[cell[:, None], cell[None, :]]
    base = np.array([0.60, 0.58, 0.55], dtype=np.float32)
    height = joints(count, SIZE / metres * 0.003)
    grout = np.array([0.30, 0.29, 0.28], dtype=np.float32)
    tile = base * (shade * (1 + 0.05 * mottle))[..., None]
    color = tile * height[..., None] + grout * (1 - height[..., None])
    save(to_srgb(color), out / "large_porcelain_tile_color.jpg")
    save(normals_of(height + 0.004 * mottle, 6.0), out / "large_porcelain_tile_normal.jpg")
    rough = 0.55 + 0.05 * mottle
    rough = np.where(height < 0.5, 0.9, rough)
    save(packed(rough, 0.58, 0.55 + 0.45 * height, 0.0), out / "large_porcelain_tile_rough_ao.jpg")


def polished_concrete(out: Path) -> None:
    """A ground and sealed slab: soft grey clouds, the cut aggregate
    showing as small light and dark stones, a satin shine."""
    rng = np.random.default_rng(9)
    metres = DRAWN["polished_concrete"]
    clouds = 0.6 * noise(rng, 160.0) + 0.3 * noise(rng, 30.0) + 0.1 * noise(rng, 4.0)
    color = np.array([0.36, 0.355, 0.345], dtype=np.float32) * (1 + 0.12 * clouds)[..., None]
    color = np.repeat(color[None], 1, axis=0)[0]
    height = np.zeros((SIZE, SIZE), np.float32)
    px = SIZE / metres
    for _ in range(5200):
        y, x = rng.uniform(0, SIZE, 2)
        r = px * rng.uniform(0.002, 0.009)
        shade = rng.choice([0.55, 0.24, 0.16, 0.45]) * rng.uniform(0.85, 1.1)
        tint = np.array([1.0, 0.98, 0.95]) if rng.uniform() < 0.6 else np.array([0.95, 0.97, 1.0])
        lo, hi = int(np.floor(y - r)), int(np.ceil(y + r)) + 1
        le, ri = int(np.floor(x - r)), int(np.ceil(x + r)) + 1
        ys, xs = np.arange(lo, hi), np.arange(le, ri)
        d = np.hypot(ys[:, None] - y, xs[None, :] - x) / r
        stone = np.clip((1.0 - d) * 3.0, 0, 1)
        block = np.ix_(ys % SIZE, xs % SIZE)
        color[block] = color[block] * (1 - stone[..., None]) + shade * tint * stone[..., None]
        height[block] = np.maximum(height[block], stone * 0.2)
    save(to_srgb(color), out / "polished_concrete_color.jpg")
    save(normals_of(height + 0.01 * clouds, 2.0), out / "polished_concrete_normal.jpg")
    rough = 0.26 + 0.05 * clouds
    save(packed(rough, 0.26, np.full_like(rough, 1.0), 0.0), out / "polished_concrete_rough_ao.jpg")


def main() -> None:
    args = sys.argv[1:]
    if args[:1] == ["--fetch"]:
        folder = Path(args[1])
        fetch(folder)
    else:
        folder = Path(args[0])
    out = Path(__file__).resolve().parent
    for name in PHOTOS:
        photo(name, folder, out)
        print(name)
    large_porcelain_tile(out)
    print("large_porcelain_tile")
    polished_concrete(out)
    print("polished_concrete")


if __name__ == "__main__":
    main()
