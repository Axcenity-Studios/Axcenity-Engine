#!/usr/bin/env python3
"""Makes the ground plants the Terrain Studio's biomes scatter
(`assets/plants/*.glb`), some drawn here and some from CC0 photographs:
Poly Haven's Grass Medium 02 blades and ambientCG's Leaf Set 012 (dry oak leaves),
Leaf Set 016 (young oak leaves) and Moss 002. Each model is built here, in
Blender, and written as one glTF binary with its maps inside, at real size
in engine units (1 unit = 0.35 m), Y up, its foot at the origin.

Needs Blender 5.3 as a Python module (`pip install bpy`) and Pillow:

    python3 -I assets/plants/bake.py --fetch <empty download folder>
    python3 -I assets/plants/bake.py <download folder> [model ...]

Names after the folder (`Fern`, `Duckweed`...) write only those models.

What each model is, its levels of detail and how it sways: README.md.
"""

import io
import json
import math
import random
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
AGENT = {"User-Agent": "axcenity-plant-bake/1.0"}
UNITS_PER_METRE = 1.0 / 0.35

# Poly Haven models (their 1k glTF and maps, plus the alpha map).
POLY_HAVEN = ["grass_medium_02"]
# ambientCG sets (1K JPEG zips).
AMBIENT_CG = ["LeafSet012", "LeafSet016", "Moss002"]


# ---------------------------------------------------------------- fetching


def download(url: str) -> bytes:
    return urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()


def fetch(folder: Path) -> None:
    for name in POLY_HAVEN:
        files = json.loads(download(f"https://api.polyhaven.com/files/{name}"))
        target = folder / name
        gltf = files["gltf"]["1k"]["gltf"]
        (target / "textures").mkdir(parents=True, exist_ok=True)
        (target / f"{name}.gltf").write_bytes(download(gltf["url"]))
        for path, file in gltf["include"].items():
            out = target / path
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(download(file["url"]))
        alpha = files["Alpha"]["1k"]
        alpha = alpha.get("png") or alpha["jpg"]
        (target / "textures" / "alpha_1k.png").write_bytes(download(alpha["url"]))
        if "dry_diff" in files:
            dry = files["dry_diff"]["1k"]["jpg"]
            (target / "textures" / f"{name}_dry_diff_1k.jpg").write_bytes(download(dry["url"]))
    for name in AMBIENT_CG:
        data = download(f"https://ambientcg.com/get?file={name}_1K-JPG.zip")
        zipfile.ZipFile(io.BytesIO(data)).extractall(folder / name)


# ---------------------------------------------------------------- pictures


def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def linear_to_srgb(c):
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def graded(rgb: np.ndarray, mean_srgb, mask=None) -> np.ndarray:
    """`rgb` (0..1 sRGB) scaled in linear light so its mean (where `mask`)
    is `mean_srgb`: scans are exposed bright, real plants are dark."""
    linear = srgb_to_linear(rgb)
    pick = linear if mask is None else linear[mask]
    target = srgb_to_linear(np.asarray(mean_srgb, dtype=np.float32) / 255.0)
    scale = target / np.maximum(pick.reshape(-1, 3).mean(0), 1e-4)
    return linear_to_srgb(linear * scale)


def bleed(rgb: np.ndarray, alpha: np.ndarray, passes: int = 24) -> np.ndarray:
    """Spreads the colour of the opaque pixels into the see-through ones
    round them, so filtered and mipmapped edges keep the leaf's colour."""
    rgb = rgb.copy()
    known = alpha > 0.5
    for _ in range(passes):
        total = np.zeros_like(rgb)
        count = np.zeros(alpha.shape, dtype=np.float32)
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)):
            shifted = np.roll(np.roll(known, dy, 0), dx, 1)
            total += np.roll(np.roll(rgb, dy, 0), dx, 1) * shifted[..., None]
            count += shifted
        grow = (~known) & (count > 0)
        rgb[grow] = total[grow] / count[grow][:, None]
        known = known | grow
    rgb[~known] = rgb[known].mean(0)
    return rgb


def eroded(mask: np.ndarray, pixels: int) -> np.ndarray:
    """`mask` less the pixels within `pixels` of its outside."""
    inside = mask.copy()
    for _ in range(pixels):
        shrunk = inside.copy()
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            shrunk &= np.roll(np.roll(inside, dy, 0), dx, 1)
        inside = shrunk
    return inside


# The blades (`BLADE_BOXES`) whose photographed tips are cut off square.
BLUNT_BLADES = (6, 7)


def pointed(alpha: np.ndarray, x0: int, x1: int, y0: int, y1: int, share: float) -> np.ndarray:
    """`alpha` with the blade in the box from (`x0`, `y0`) to (`x1`, `y1`)
    narrowed to a point over the top `share` of its length: each row there
    keeps the middle of what it covers, a share that grows from 0 at the
    tip, with a soft pixel at each side."""
    alpha = alpha.copy()
    rows = [y for y in range(y0, y1 + 1) if (alpha[y, x0 : x1 + 1] > 0.5).any()]
    if not rows:
        return alpha
    top, length = rows[0], max(1.0, (rows[-1] - rows[0]) * share)
    xs = np.arange(x0, x1 + 1, dtype=np.float32)
    for y in rows:
        t = (y - top) / length
        if t >= 1.0:
            break
        covered = np.nonzero(alpha[y, x0 : x1 + 1] > 0.5)[0] + x0
        middle = (covered.min() + covered.max()) / 2.0
        half = (covered.max() - covered.min() + 1) / 2.0 * np.sqrt(t)
        alpha[y, x0 : x1 + 1] *= np.clip(half - np.abs(xs - middle) + 0.5, 0.0, 1.0)
    return alpha


# How far in from a blade's edge (pixels) its photograph's black ground
# shows, and how dark against the blade's colour further in a pixel
# there is to count as it.
EDGE_PIXELS = 3
EDGE_DARK = 0.92


def connected_to(mask: np.ndarray, seed: np.ndarray, steps: int = 4000) -> np.ndarray:
    """The pixels of `mask` joined to `seed` (4-neighbours)."""
    reached = seed & mask
    for _ in range(steps):
        grown = reached.copy()
        grown[1:] |= reached[:-1]
        grown[:-1] |= reached[1:]
        grown[:, 1:] |= reached[:, :-1]
        grown[:, :-1] |= reached[:, 1:]
        grown &= mask
        if (grown == reached).all():
            break
        reached = grown
    return reached


def load(path: Path, mode: str = "RGB", size=None) -> np.ndarray:
    image = Image.open(path).convert(mode)
    if size and image.size != size:
        image = image.resize(size, Image.LANCZOS)
    return np.asarray(image, dtype=np.float32) / 255.0


def save_png(path: Path, rgb: np.ndarray, alpha: np.ndarray | None = None) -> None:
    pixels = np.clip(rgb * 255.0 + 0.5, 0, 255).astype(np.uint8)
    if alpha is not None:
        a = np.clip(alpha * 255.0 + 0.5, 0, 255).astype(np.uint8)
        Image.fromarray(np.dstack([pixels, a]), "RGBA").save(path)
    else:
        Image.fromarray(pixels, "RGB").save(path)


def save_jpg(path: Path, rgb: np.ndarray) -> None:
    pixels = np.clip(rgb * 255.0 + 0.5, 0, 255).astype(np.uint8)
    Image.fromarray(pixels, "RGB").save(path, quality=90)


def orm(occlusion: np.ndarray, roughness: np.ndarray) -> np.ndarray:
    """glTF's packing: red occlusion, green roughness, blue metalness 0."""
    return np.dstack([occlusion, roughness, np.zeros_like(roughness)])


def lady_fern_maps(out: Path):
    """Four lady fern fronds, drawn (the coordinator's look at round 1: a
    stiff ladder of one row of teeth; the forest's common fern is lacy):
    each frond lance-shaped, widest below its middle, a bare stalk at its
    foot, its pinnae alternating up the rachis and each divided again into
    rounded, toothed pinnules that shrink toward the pinna's tip. Two
    fresh green, one deeper and one yellowing; a paler rachis."""
    width, height, over = 512, 2048, 2
    looks = [(84, 128, 44), (92, 136, 46), (70, 108, 38), (122, 136, 52)]
    atlas = np.zeros((height, width * 4, 3), np.float32)
    alpha = np.zeros((height, width * 4), np.float32)
    for cell, base_colour in enumerate(looks):
        rng = random.Random(90 + cell)
        w, h = width * over, height * over
        colour = Image.new("RGB", (w, h), base_colour)
        cut = Image.new("L", (w, h), 0)
        paint, mask = ImageDraw.Draw(colour), ImageDraw.Draw(cut)
        mid, foot, tip = w / 2, h * 0.995, h * 0.01
        widest = w * 0.47

        def at(f):
            return foot + (tip - foot) * f

        def half_width(f):
            # Leafy nearly to the foot, the lowest pinnae a third as long
            # (a lady fern's spread from its crown at the ground; a bare
            # sixth read as a palm on a bundle of stalks).
            g = (f - 0.02) / 0.98
            if g <= 0:
                return 0.0
            return widest * max(math.sin(math.pi * g ** 0.75) ** 0.85, 0.34 * (1 - g) ** 2)

        pinnae = 21
        for i in range(pinnae):
            f = 0.04 + 0.93 * (i + 0.5) / pinnae
            for side in (-1, 1):
                g = f + (0.012 if side > 0 else 0.0)
                reach = half_width(g) * rng.uniform(0.9, 1.0)
                if reach < w * 0.03:
                    continue
                y0 = at(g)
                # Up and out from the rachis, bending a little toward the tip.
                angle = math.radians(rng.uniform(58, 68))
                dx, dy = math.sin(angle) * side, -math.cos(angle)
                length = reach / math.sin(angle)
                shade = rng.uniform(-10, 10)
                fill = tuple(int(c + shade) for c in base_colour)
                pinnules = max(3, int(length / (w * 0.036)))
                for k in range(pinnules):
                    t = (k + 0.5) / pinnules
                    px, py = mid + dx * length * t, y0 + dy * length * t
                    size = w * 0.044 * (1.15 - 0.55 * t) * rng.uniform(0.9, 1.1)
                    for lobe in (-1, 1):
                        # Each pinnule leans toward the pinna's tip.
                        lx, ly = -dy * lobe, dx * lobe
                        ax, ay = lx * 0.85 + dx * 0.5, ly * 0.85 + dy * 0.5
                        points = []
                        for m in range(14):
                            a = m / 14 * math.tau
                            r = size * (1.0 + 0.08 * math.cos(5 * a))
                            ex = math.cos(a) * r * 0.5
                            ey = math.sin(a) * r * 0.42 + r * 0.5
                            points.append((px + ax * ey - ay * ex, py + ay * ey + ax * ex))
                        paint.polygon(points, fill=fill)
                        mask.polygon(points, fill=255)
                end = (mid + dx * length, y0 + dy * length)
                paint.line([(mid, y0), end], fill=tuple(int(c * 1.18) for c in base_colour), width=over * 2)
                mask.line([(mid, y0), end], fill=255, width=over * 2)
        # The bare stalk green-brown, as a lady fern's stipe.
        stalk = (int(base_colour[0] * 1.25 + 26), int(base_colour[1] * 1.0 + 6), int(base_colour[2] * 0.9 + 4))
        paint.line([(mid, foot), (mid, tip + h * 0.02)], fill=stalk, width=over * 4)
        mask.line([(mid, foot), (mid, tip + h * 0.02)], fill=255, width=over * 4)
        c = np.asarray(colour.resize((width, height), Image.LANCZOS), np.float32) / 255.0
        a = np.asarray(cut.resize((width, height), Image.LANCZOS), np.float32) / 255.0
        # Darker toward the foot, where the crown shades it.
        t = np.linspace(0, 1, height)[::-1][:, None, None]
        c = c * (0.78 + 0.22 * np.clip(t / 0.35, 0, 1))
        atlas[:, cell * width : (cell + 1) * width] = c
        alpha[:, cell * width : (cell + 1) * width] = np.where(a > 0.5, 1.0, 0.0)
    save_png(out / "fern_color.png", bleed(atlas, alpha, 8), alpha)
    flat = np.zeros((height, width * 4, 3), np.float32)
    flat[..., :] = (0.5, 0.5, 1.0)
    save_jpg(out / "fern_normal.jpg", flat)
    save_jpg(out / "fern_orm.jpg", orm(np.ones((height, width * 4), np.float32), np.full((height, width * 4), 0.72, np.float32)))
    return [(c / 4, (c + 1) / 4, 0.0, 1.0) for c in range(4)]


def litter_maps(src: Path, out: Path):
    """Leaf Set 012's eight dry oak leaves, each half size in a 4 x 8 grid
    of 256 x 128 cells, four times over: dry pale tan-ochre, orange-brown,
    an older brown and dark, damp leaves, as a forest floor's are (the dry ones
    lighter than the soil they lie on, which is what makes them read as
    leaves; the damp ones lie beneath and at the rim)."""
    folder = src / "LeafSet012"
    rgb = load(folder / "LeafSet012_1K-JPG_Color.jpg", size=(1024, 1024))
    alpha = load(folder / "LeafSet012_1K-JPG_Opacity.jpg", "L", (1024, 1024))
    normal = load(folder / "LeafSet012_1K-JPG_NormalGL.jpg", size=(1024, 1024))
    rough = load(folder / "LeafSet012_1K-JPG_Roughness.jpg", "L", (1024, 1024))
    solid = alpha > 0.5
    looks = [(184, 144, 84), (150, 100, 52), (112, 76, 46), (70, 50, 34)]
    atlas = np.zeros((1024, 1024, 3), np.float32)
    atlas_alpha = np.zeros((1024, 1024), np.float32)
    atlas_normal = np.zeros((1024, 1024, 3), np.float32) + [0.5, 0.5, 1.0]
    atlas_rough = np.ones((1024, 1024), np.float32)
    cells = []
    # The source's cells: two across (512 wide), four down (256 tall).
    sources = [(col * 512, row * 256) for row in range(4) for col in range(2)]
    for look, mean in enumerate(looks):
        tinted = graded(rgb, mean, solid)
        for index, (sx, sy) in enumerate(sources):
            slot = look * 8 + index
            cx, cy = (slot % 4) * 256, (slot // 4) * 128
            if cy >= 1024:
                break

            def half(values):
                image = Image.fromarray(
                    np.clip(values * 255 + 0.5, 0, 255).astype(np.uint8)
                ).resize((256, 128), Image.LANCZOS)
                return np.asarray(image, np.float32) / 255.0

            atlas[cy : cy + 128, cx : cx + 256] = half(tinted[sy : sy + 256, sx : sx + 512])
            atlas_alpha[cy : cy + 128, cx : cx + 256] = half(alpha[sy : sy + 256, sx : sx + 512])
            atlas_normal[cy : cy + 128, cx : cx + 256] = half(normal[sy : sy + 256, sx : sx + 512])
            atlas_rough[cy : cy + 128, cx : cx + 256] = half(rough[sy : sy + 256, sx : sx + 512])
            cells.append((cx / 1024, (cx + 256) / 1024, 1 - (cy + 128) / 1024, 1 - cy / 1024))
    atlas = bleed(atlas, atlas_alpha)
    save_png(out / "litter_color.png", atlas, atlas_alpha)
    save_jpg(out / "litter_normal.jpg", atlas_normal)
    save_jpg(out / "litter_orm.jpg", orm(np.ones_like(atlas_rough), np.clip(atlas_rough, 0.6, 1)))
    return cells


def seedling_maps(src: Path, out: Path):
    """Leaf Set 016's six young oak leaves, graded to a shaded green."""
    folder = src / "LeafSet016"
    rgb = load(folder / "LeafSet016_1K-JPG_Color.jpg", size=(1024, 1024))
    alpha = load(folder / "LeafSet016_1K-JPG_Opacity.jpg", "L", (1024, 1024))
    normal = load(folder / "LeafSet016_1K-JPG_NormalGL.jpg", size=(1024, 1024))
    rough = load(folder / "LeafSet016_1K-JPG_Roughness.jpg", "L", (1024, 1024))
    rgb = graded(rgb, (84, 104, 42), alpha > 0.5)
    # A stalk's brown in the map's empty bottom-right corner, for the stems.
    rgb[1000:, 1000:] = [0.24, 0.17, 0.1]
    alpha[1000:, 1000:] = 1.0
    rgb = bleed(rgb, alpha)
    save_png(out / "seedling_color.png", rgb, alpha)
    save_jpg(out / "seedling_normal.jpg", normal)
    # Duller than the scan: at 0.45 the leaves shone white in the sun.
    save_jpg(out / "seedling_orm.jpg", orm(np.ones_like(rough), np.clip(rough, 0.68, 1)))
    columns = [(37, 325), (346, 640), (675, 956)]
    rows = [(35, 467), (573, 966)]
    cells = [
        (x0 / 1024, x1 / 1024, 1 - y1 / 1024, 1 - y0 / 1024) for y0, y1 in rows for x0, x1 in columns
    ]
    stalk = (1004 / 1024, 1020 / 1024, 4 / 1024, 20 / 1024)
    return cells, stalk


def blob(size: int, seed: int) -> np.ndarray:
    """A soft-edged patch shape, 0 to 1, its rim broken up by noise."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:size, 0:size] / (size - 1) * 2 - 1
    angle = np.arctan2(y, x)
    radius = np.hypot(x, y)
    edge = 0.8
    for k in range(2, 9):
        edge = edge + rng.uniform(-0.06, 0.06) * np.cos(k * angle + rng.uniform(0, 6.28))
    noise = np.asarray(
        Image.fromarray((rng.random((size // 8, size // 8)) * 255).astype(np.uint8)).resize(
            (size, size), Image.BICUBIC
        ),
        np.float32,
    ) / 255.0
    edge = edge + (noise - 0.5) * 0.18
    return np.clip((edge - radius) / 0.06, 0, 1)


def moss_maps(src: Path, out: Path):
    """Two moss patches side by side: Moss 002's photograph, darkened to a
    shaded cushion moss, inside two noise-edged shapes."""
    folder = src / "Moss002"
    rgb = load(folder / "Moss002_1K-JPG_Color.jpg", size=(1024, 1024))
    normal = load(folder / "Moss002_1K-JPG_NormalGL.jpg", size=(1024, 1024))
    ao = load(folder / "Moss002_1K-JPG_AmbientOcclusion.jpg", "L", (1024, 1024))
    rough = load(folder / "Moss002_1K-JPG_Roughness.jpg", "L", (1024, 1024))
    # Olive and darker: the brighter grade and its tips read lime in the
    # engine's sun (the engine shots, 2026-12-24).
    rgb = graded(rgb, (62, 80, 32))
    # Cushion moss isn't one green: brighter, yellower clumps and darker,
    # browner hollows, in patches a few centimetres across.
    rng = np.random.default_rng(41)
    patches = np.asarray(
        Image.fromarray((rng.random((24, 24)) * 255).astype(np.uint8)).resize(
            (1024, 1024), Image.BICUBIC
        ),
        np.float32,
    )[..., None] / 255.0
    tint = np.concatenate([0.9 + 0.25 * patches, np.ones_like(patches), 1.1 - 0.4 * patches], axis=2)
    rgb = np.clip(rgb * (0.75 + 0.5 * patches) * tint, 0, 1)
    atlas = np.zeros((512, 1024, 3), np.float32)
    alpha = np.zeros((512, 1024), np.float32)
    for half in range(2):
        x = half * 512
        atlas[:, x : x + 512] = rgb[256 * half : 256 * half + 512, x : x + 512]
        shape = blob(512, 7 + half) > 0.5
        seed = np.zeros_like(shape)
        seed[250:262, 250:262] = True
        alpha[:, x : x + 512] = connected_to(shape, seed)
    alpha = np.where(alpha > 0.5, 1.0, 0.0)
    atlas = bleed(atlas, alpha, 8)
    save_png(out / "moss_color.png", atlas, alpha)
    save_jpg(out / "moss_normal.jpg", normal[:512])
    save_jpg(out / "moss_orm.jpg", orm(ao[:512], rough[:512]))
    # The velvet: a shell a few millimetres above the cushion showing only
    # scattered moss tips, brighter and yellower where they catch the light.
    # It reaches a little past the cushion's rim, thinning out, so the edge
    # is soft instead of cut.
    grown = np.asarray(
        Image.fromarray((alpha * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(15)).filter(
            ImageFilter.GaussianBlur(6)
        ),
        np.float32,
    ) / 255.0
    # At half size: the tips are specks, and noise doesn't compress.
    grown = grown[::2, ::2]
    tips = rng.random(grown.shape) < 0.42 * np.clip(grown * 1.4, 0, 1)
    fuzz = np.where(tips, 1.0, 0.0)
    # A little lighter and yellower, so the cushion's top still reads in
    # shade (not much: brighter tips made the cushions lime).
    tip_color = np.clip(atlas[::2, ::2] * np.array([1.25, 1.2, 0.85]), 0, 1)
    save_png(out / "mossfuzz_color.png", bleed(tip_color, fuzz, 4), fuzz)
    save_jpg(out / "mossfuzz_normal.jpg", normal[:512:2, ::2])
    save_jpg(out / "mossfuzz_orm.jpg", orm(np.clip(ao[:512:2, ::2] * 0.5 + 0.5, 0, 1), rough[:512:2, ::2]))
    # A pine floor's moss in the open: the same cushions, paler and
    # yellower, a little greyed (Paul's target: pale yellow-green mounds;
    # the olive read dark and saturated beside it in the round 8 shots).
    pale = graded(atlas, (112, 124, 62), alpha > 0.5)
    pale = pale * 0.85 + pale.mean(axis=-1, keepdims=True) * 0.15
    save_png(out / "mosspale_color.png", bleed(pale, alpha, 8), alpha)
    save_jpg(out / "mosspale_normal.jpg", normal[:512])
    save_jpg(out / "mosspale_orm.jpg", orm(ao[:512], rough[:512]))
    pale_tips = np.clip(pale[::2, ::2] * np.array([1.15, 1.12, 0.9]), 0, 1)
    save_png(out / "mosspalefuzz_color.png", bleed(pale_tips, fuzz, 4), fuzz)
    save_jpg(out / "mosspalefuzz_normal.jpg", normal[:512:2, ::2])
    save_jpg(out / "mosspalefuzz_orm.jpg", orm(np.clip(ao[:512:2, ::2] * 0.5 + 0.5, 0, 1), rough[:512:2, ::2]))
    return [(0.0, 0.5, 0.0, 1.0), (0.5, 1.0, 0.0, 1.0)]


def moss_drift_maps(src: Path, out: Path):
    """A drift of moss (the taiga's carpet, Paul's notes 2026-12-24: no
    round, stamped pads): Moss 002's photograph in a long, lobed shape
    whose outer part breaks up into tufts and specks, thinning out to
    nothing, so drifts that overlap read as one irregular carpet."""
    folder = src / "Moss002"
    # Olive, not lime: the engine's sun made the brighter grade neon
    # (2026-12-24 shots against Paul's target).
    rgb = graded(load(folder / "Moss002_1K-JPG_Color.jpg", size=(1024, 1024)), (62, 74, 34))
    normal = load(folder / "Moss002_1K-JPG_NormalGL.jpg", size=(1024, 1024))
    ao = load(folder / "Moss002_1K-JPG_AmbientOcclusion.jpg", "L", (1024, 1024))
    rough = load(folder / "Moss002_1K-JPG_Roughness.jpg", "L", (1024, 1024))
    rng = np.random.default_rng(43)
    height, width = 512, 1024
    patches = noise(1024, 20, rng)[:height, :, None]
    tint = np.concatenate([0.9 + 0.25 * patches, np.ones_like(patches), 1.1 - 0.4 * patches], axis=2)
    rgb = np.clip(rgb[:height] * (0.75 + 0.5 * patches) * tint, 0, 1)
    y, x = np.mgrid[0:height, 0:width].astype(np.float32)
    x = x / (width - 1) * 2 - 1
    y = y / (height - 1) * 2 - 1
    # 0 in the middle, 1 at the ellipse's edge, pushed in and out by
    # broad lobes.
    lobes = noise(1024, 5, rng)[:height, :width]
    distance = np.hypot(x, y) / (0.75 + 0.45 * lobes)
    # Moss in tufts a centimetre or two across: clumpy fine noise.
    tufts = 0.65 * noise(1024, 90, rng)[:height] + 0.35 * noise(1024, 40, rng)[:height]
    solid = np.clip((0.5 - distance) / 0.15, 0, 1)
    # A wide, ragged edge (Paul's notes, 2026-12-24: the drifts' edges
    # read crisp against the needles): tufts thin out over most of the
    # outer half, and the moss there dulls and browns into the floor's
    # colours, as moss does where needles fall into it.
    feather = np.clip((1.05 - distance) / 0.6, 0, 1) ** 1.3
    alpha = np.where((solid > 0.5) | (tufts < feather * 0.8), 1.0, 0.0)
    edge = np.clip((distance - 0.3) / 0.65, 0, 1)[..., None]
    floor = np.array([128, 92, 58], np.float32) / 255.0
    rgb = srgb_to_linear(rgb) * (1 - 0.6 * edge) + srgb_to_linear(floor) * 0.6 * edge
    rgb = linear_to_srgb(rgb)
    rgb = bleed(rgb, alpha, 8)
    save_png(out / "mossdrift_color.png", rgb, alpha)
    save_jpg(out / "mossdrift_normal.jpg", normal[:height])
    save_jpg(out / "mossdrift_orm.jpg", orm(ao[:height], rough[:height]))
    # The tips' shell, as the cushions have, reaching a little past the
    # moss into the specks.
    grown = np.asarray(
        Image.fromarray((alpha * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(9)).filter(
            ImageFilter.GaussianBlur(6)
        ),
        np.float32,
    )[::2, ::2] / 255.0
    tips = rng.random(grown.shape) < 0.4 * np.clip(grown * 1.4, 0, 1)
    fuzz = np.where(tips, 1.0, 0.0)
    tip_color = np.clip(rgb[::2, ::2] * np.array([1.25, 1.2, 0.85]), 0, 1)
    save_png(out / "mossdriftfuzz_color.png", bleed(tip_color, fuzz, 4), fuzz)
    save_jpg(out / "mossdriftfuzz_normal.jpg", normal[:height:2, ::2])
    save_jpg(out / "mossdriftfuzz_orm.jpg", orm(np.clip(ao[:height:2, ::2] * 0.5 + 0.5, 0, 1), rough[:height:2, ::2]))
    # Where the drift is solid, for its hummocks: 1 inside, 0 at the specks.
    return solid


def needle_maps(src: Path, out: Path):
    """Fallen pine needles, drawn: a 1024 card (15 cm across) of a few
    hundred crossing needles, each a thin, slightly curved stroke in pairs
    from a sheath, mostly warm russet and ochre with some grey-brown old
    ones and a few still greenish."""
    from PIL import ImageDraw

    rng = np.random.default_rng(17)
    size = 1024
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    # Lighter than the needle ground, each outlined darker, so the needles
    # read one by one over its shaded gaps (the engine shots of 2026-12-24
    # showed the carpet as smooth soil beside Paul's target).
    looks = [
        ((150, 96, 56), 0.34),  # russet
        ((172, 128, 80), 0.28),  # ochre tan
        ((128, 108, 86), 0.22),  # old grey-brown
        ((184, 158, 118), 0.10),  # bleached
        ((112, 104, 58), 0.06),  # fresh, still greenish
    ]
    colours = [c for c, _ in looks]
    weights = np.array([w for _, w in looks])
    middle = size / 2
    for _ in range(320):
        base = colours[rng.choice(len(colours), p=weights / weights.sum())]
        shade = rng.uniform(0.8, 1.15)
        # Inside a round card, thinning out to its rim, so no straight
        # card edge shows.
        a, d = rng.uniform(0, math.tau), middle * 0.8 * math.sqrt(rng.random())
        x, y = middle + d * math.cos(a), middle + d * math.sin(a)
        angle = rng.uniform(0, math.tau)
        length = rng.uniform(200, 340)
        # Shorten a needle that would leave the card.
        reach = middle * 0.97
        while length > 60 and math.hypot(x + math.cos(angle) * length - middle, y + math.sin(angle) * length - middle) > reach:
            length *= 0.85
        bend = rng.uniform(-0.25, 0.25)
        for pair in range(2):
            spread = (pair - 0.5) * rng.uniform(0.05, 0.25)
            points = []
            for t in np.linspace(0, 1, 8):
                a = angle + spread + bend * t
                points.append((x + math.cos(a) * length * t, y + math.sin(a) * length * t))
            colour = tuple(int(min(255, c * shade * rng.uniform(0.92, 1.08))) for c in base) + (255,)
            width = int(rng.uniform(5, 8))
            # Its shaded side and the gap it lies over: a darker, wider line
            # under it, a little off to one side.
            dark = tuple(int(c * 0.45) for c in colour[:3]) + (255,)
            draw.line([(px + 1.5, py + 2.5) for px, py in points], fill=dark, width=width + 3, joint="curve")
            draw.line(points, fill=colour, width=width, joint="curve")
        # The sheath where a pair meets: a darker dot.
        draw.ellipse([x - 5, y - 5, x + 5, y + 5], fill=(70, 48, 32, 255))
    pixels = np.asarray(image, np.float32) / 255.0
    alpha = np.where(pixels[..., 3] > 0.5, 1.0, 0.0)
    flat_maps(out, "needles", bleed(pixels[..., :3], alpha, 8), alpha, roughness=0.75)


# Grass Medium 02's single blades (2048-texel boxes x0, x1, y0, y1), each
# standing with its foot at the bottom.
BLADE_BOXES = [
    (68, 339, 76, 1975),
    (308, 567, 396, 1987),
    (740, 835, 484, 1487),
    (924, 1255, 120, 1563),
    (1132, 1295, 920, 1647),
    (1376, 1595, 364, 1827),
    (1632, 1739, 536, 1267),
    (1660, 1751, 1500, 2043),
    (1792, 2007, 76, 2047),
]


def blade_maps(src: Path, out: Path):
    """Grass Medium 02's grass blades, each cleaned of its neighbours (only
    what joins its foot is kept), twice: graded to a sedge's green, and its
    own dry picture graded to sun-bleached straw."""
    folder = src / "grass_medium_02" / "textures"
    alpha = load(folder / "alpha_1k.png", "L", (1024, 1024))
    green = load(folder / "grass_medium_02_diff_1k.jpg", size=(1024, 1024))
    dry = load(folder / "grass_medium_02_dry_diff_1k.jpg", size=(1024, 1024))
    normal = load(folder / "grass_medium_02_nor_gl_1k.jpg", size=(1024, 1024))
    arm = load(folder / "grass_medium_02_arm_1k.jpg", size=(1024, 1024))
    solid = alpha > 0.5
    keep = np.zeros_like(solid)
    rects = []
    for x0, x1, y0, y1 in BLADE_BOXES:
        x0, x1, y0, y1 = x0 // 2, x1 // 2, y0 // 2, min(1023, y1 // 2)
        box = np.zeros_like(solid)
        box[y0 : y1 + 1, x0 : x1 + 1] = True
        seed = np.zeros_like(solid)
        seed[max(y0, y1 - 6) : y1 + 1, x0 : x1 + 1] = True
        keep |= connected_to(solid & box, solid & seed)
        rects.append((x0 / 1024, (x1 + 1) / 1024, 1 - (y1 + 1) / 1024, 1 - y0 / 1024))
    alpha = np.where(keep, alpha, 0.0)
    # Two blades were photographed with their tips cut off square: they
    # narrow to a point over their top quarter instead.
    for index in BLUNT_BLADES:
        x0, x1, y0, y1 = (v // 2 for v in BLADE_BOXES[index])
        y1 = min(1023, y1)
        alpha = pointed(alpha, x0, x1, y0, y1, 0.25)
        # Bits the narrowing cut off from the blade go.
        box = np.zeros_like(solid)
        box[y0 : y1 + 1, x0 : x1 + 1] = True
        seed = np.zeros_like(solid)
        seed[max(y0, y1 - 6) : y1 + 1, x0 : x1 + 1] = True
        held = connected_to(box & (alpha > 0.5), seed & (alpha > 0.5))
        alpha = np.where(box & ~held, 0.0, alpha)
    keep &= alpha > 0.5
    rough = orm(arm[..., 0], np.clip(arm[..., 1] * 0.9 + 0.1, 0, 1))
    # The dune grass's straw is the dry picture with its green taken out
    # and graded pale; a desert scrub's is the same straw, darker and
    # browner, so a far bush reads against pale sand (the round 6 shots:
    # tan blades vanished into it) without the olive that made it a house
    # plant on the sand (the round 7 and 8 shots).
    straw = dry.mean(axis=-1, keepdims=True) * 0.6 + dry * 0.4
    # The scrub's nearly all grey-brown: dead, sun-dried leaves (the round 9
    # shots: still a green tuft in the late sun).
    dead = dry.mean(axis=-1, keepdims=True) * 0.85 + dry * 0.15
    # The photograph's blades are cut from a black ground, so the pixels
    # along their edges are nearly black: up close every blade had a black
    # outline, and a thin far one was drawn as a row of black specks (the
    # bank plants' shots, 2026-12-30). Those edge pixels take the colour
    # of the blade inside them, as the see-through ones round it do.
    edge = keep & ~eroded(keep, EDGE_PIXELS)
    for stem, rgb, mean in (
        ("blades", green, (76, 94, 38)),
        ("dryblades", straw, (166, 142, 96)),
        ("scrubblades", dead, (128, 110, 86)),
    ):
        rgb = graded(rgb, mean, keep)
        # What the edge would be from the blade further in, and where the
        # edge is darker than that, it (a half-black pixel started a dark
        # tick along the edge when it was kept, review of 2026-12-30).
        inner = bleed(rgb, np.where(keep & ~edge, 1.0, 0.0), EDGE_PIXELS + 2)
        dark = edge & (rgb.mean(-1) < EDGE_DARK * inner.mean(-1))
        rgb = np.where(dark[..., None], inner, rgb)
        save_png(out / f"{stem}_color.png", bleed(rgb, alpha), alpha)
        save_jpg(out / f"{stem}_normal.jpg", normal)
        save_jpg(out / f"{stem}_orm.jpg", rough)
    return rects


def dry_stem_maps(out: Path):
    """A dead grass stem's: flat grey-brown, a little paler along it."""
    v = np.linspace(0.85, 1.1, 64)[:, None, None]
    rgb = np.broadcast_to(np.array([0.46, 0.38, 0.27]) * v, (64, 64, 3)).copy()
    flat_maps(out, "drystem", rgb, roughness=0.85)


def spray_maps(src: Path, out: Path):
    """The tree textures' spruce sprays (four across, two down, each stem
    at its cell's bottom middle), at half size, for the spruce seedling."""
    trees = HERE.parent / "trees" / "textures"
    stem, picture = "spruce", "needles_spruce"
    image = Image.open(trees / f"{picture}.png").convert("RGBA").resize((1024, 1024), Image.LANCZOS)
    # A seedling in the open is lighter than a shaded tree's needles:
    # theirs read nearly black from above (the round 7 shots), and greyer
    # (saturated beside the target, round 8).
    pixels = np.asarray(image, np.float32) / 255.0
    solid = pixels[..., 3] > 0.5
    rgb = graded(pixels[..., :3], (82, 98, 64), solid)
    save_png(out / f"{stem}_color.png", rgb, pixels[..., 3])
    for kind in ("normal", "orm"):
        maps = Image.open(trees / f"{picture}_{kind}.jpg").convert("RGB").resize((1024, 1024), Image.LANCZOS)
        if kind == "orm":
            # Seen from above in the sun, a seedling's needles at the
            # tree's roughness shine white: make them duller.
            o, r, m = maps.split()
            maps = Image.merge("RGB", (o, r.point(lambda v: max(v, 190)), m))
        maps.save(out / f"{stem}_{kind}.jpg", quality=90)
    return [(c / 4, (c + 1) / 4, 0.5 * (1 - r), 0.5 * (2 - r)) for r in range(2) for c in range(4)]


def flat_maps(out: Path, stem: str, rgb: np.ndarray, alpha=None, roughness=0.8):
    """Maps for a surface drawn here: `rgb` (0..1 sRGB), a flat normal map
    and an ORM of `roughness`."""
    save_png(out / f"{stem}_color.png", rgb, alpha)
    flat = np.zeros(rgb.shape[:2] + (3,), np.float32) + [0.5, 0.5, 1.0]
    save_jpg(out / f"{stem}_normal.jpg", flat)
    save_jpg(out / f"{stem}_orm.jpg", orm(np.ones(rgb.shape[:2]), np.full(rgb.shape[:2], roughness)))


def noise(size: int, cells: int, rng) -> np.ndarray:
    """Smooth value noise, 0 to 1, `cells` blobs across."""
    small = (rng.random((cells, cells)) * 255).astype(np.uint8)
    return np.asarray(Image.fromarray(small).resize((size, size), Image.BICUBIC), np.float32) / 255.0


def cattail_maps(src: Path, out: Path):
    """A cattail's stalk (left half: green) and its seed head (right half:
    the brown velvet of packed seeds, darker in streaks)."""
    rng = np.random.default_rng(5)
    rgb = np.zeros((256, 256, 3), np.float32)
    rgb[:, :128] = np.array([0.30, 0.36, 0.16]) * (0.85 + 0.3 * noise(256, 16, rng)[:, :128, None])
    velvet = 0.7 + 0.3 * noise(256, 64, rng)[:, 128:, None] + 0.15 * (rng.random((256, 128, 1)) - 0.5)
    # A warm, cinnamon brown, so the heads read brown against the reeds
    # (the target's swamp, 2026-12-24) and not as dark stubs.
    rgb[:, 128:] = np.array([0.40, 0.24, 0.12]) * velvet
    flat_maps(out, "cattail", np.clip(rgb, 0, 1), roughness=0.9)


def duckweed_maps(src: Path, out: Path):
    """A film of duckweed: hundreds of tiny round fronds, a dull
    yellowish green, crowded in drifts with gaps of water between, thinning
    out towards the card's ragged rim so no straight side shows."""
    from PIL import ImageDraw

    rng = np.random.default_rng(9)
    size = 512
    density = noise(size, 6, rng)
    y, x = np.mgrid[0:size, 0:size] / (size - 1) * 2 - 1
    # A wide, broken rim: the film thins out over its outer third into
    # loose fronds, so no mat ends in a line (Paul's notes, 2026-12-24).
    edge = np.clip((0.95 - np.hypot(x, y) + (noise(size, 8, rng) - 0.5) * 0.45) / 0.6, 0, 1)
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    # Many small fronds with water between, not a sheet (the round 10
    # shots: broad fronds crowded into pale green mats).
    for _ in range(9000):
        x, y = rng.uniform(0, size, 2)
        here = int(y) % size, int(x) % size
        if rng.random() > density[here] ** 2.0 * 1.1 * edge[here] ** 1.5:
            continue
        r = rng.uniform(1.4, 3.4)
        shade = rng.uniform(0.7, 1.1)
        # A dull, olive green, some fronds yellower: brighter read as neon
        # on the dark water in the engine (2026-12-24 shots).
        yellow = rng.uniform(0.0, 0.25)
        green = (int((70 + 40 * yellow) * shade), int(88 * shade), int(34 * shade), 255)
        draw.ellipse([x - r, y - r * 0.8, x + r, y + r * 0.8], fill=green)
    pixels = np.asarray(image, np.float32) / 255.0
    alpha = np.where(pixels[..., 3] > 0.5, 1.0, 0.0)
    # Wet but not glassy: at 0.35 the fronds caught the sun as white.
    flat_maps(out, "duckweed", bleed(pixels[..., :3], alpha, 6), alpha, roughness=0.6)


def cone_maps(src: Path, out: Path):
    """Pine cone scales: the tree textures' pine bark, graded to a dry
    cone's brown."""
    trees = HERE.parent / "trees" / "textures"
    color = graded(load(trees / "bark_pine_color.jpg", size=(512, 512)), (112, 80, 52))
    save_png(out / "cone_color.png", color)
    for kind in ("normal", "orm"):
        Image.open(trees / f"bark_pine_{kind}.jpg").convert("RGB").resize((512, 512), Image.LANCZOS).save(
            out / f"cone_{kind}.jpg", quality=90
        )


def bark_chip_maps(src: Path, out: Path):
    """Pieces of pine bark that have flaked off a trunk: the left half of
    the map is the outer bark (the tree textures' pine bark, graded to a
    weathered grey-brown), the right half the smooth, warm red-brown inner
    face and broken edges."""
    trees = HERE.parent / "trees" / "textures"
    bark = load(trees / "bark_pine_color.jpg", size=(512, 512))
    outer = graded(bark, (104, 82, 64))
    # Duller than fresh: an orange inner face stood out on the needles.
    inner = graded(bark * 0.35 + 0.65 * bark.mean(), (116, 84, 62))
    save_png(out / "barkchip_color.png", np.concatenate([outer[:, :256], inner[:, 256:]], axis=1))
    normal = load(trees / "bark_pine_normal.jpg", size=(512, 512))
    flat = np.zeros_like(normal) + [0.5, 0.5, 1.0]
    save_jpg(out / "barkchip_normal.jpg", np.concatenate([normal[:, :256], flat[:, 256:]], axis=1))
    rough = np.concatenate([np.full((512, 256), 0.9), np.full((512, 256), 0.7)], axis=1)
    save_jpg(out / "barkchip_orm.jpg", orm(np.ones((512, 512)), rough))


# ---------------------------------------------------------------- Blender


def blender():
    import bpy

    return bpy


def reset():
    bpy = blender()
    bpy.ops.wm.read_factory_settings(use_empty=True)


def image_node(tree, path: Path, non_color: bool):
    bpy = blender()
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image = bpy.data.images.load(str(path))
    if non_color:
        node.image.colorspace_settings.name = "Non-Color"
    return node


def material(name: str, maps: Path, stem: str, extras: dict, cut_out: bool = True, two_sided: bool = True):
    """A glTF-ready material from `<stem>_color.png`, `_normal.jpg` and
    `_orm.jpg`, its `extras` (the engine's wind and leaf keys) kept as
    custom properties, which the exporter writes. A one-sided material
    (`two_sided` False) is for cards built facing both ways, each lit by
    its own normals: a two-sided card's back is lit with its normals
    turned round."""
    bpy = blender()
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    bsdf = tree.nodes["Principled BSDF"]
    color = image_node(tree, maps / f"{stem}_color.png", False)
    tree.links.new(color.outputs["Color"], bsdf.inputs["Base Color"])
    if cut_out:
        # A Round between them is how the exporter knows a cut-out
        # (glTF MASK at 0.5) from a blend.
        clip = tree.nodes.new("ShaderNodeMath")
        clip.operation = "ROUND"
        tree.links.new(color.outputs["Alpha"], clip.inputs[0])
        tree.links.new(clip.outputs[0], bsdf.inputs["Alpha"])
        mat.surface_render_method = "DITHERED"
    normal = image_node(tree, maps / f"{stem}_normal.jpg", True)
    normal_map = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(normal.outputs["Color"], normal_map.inputs["Color"])
    tree.links.new(normal_map.outputs["Normal"], bsdf.inputs["Normal"])
    packed = image_node(tree, maps / f"{stem}_orm.jpg", True)
    split = tree.nodes.new("ShaderNodeSeparateColor")
    tree.links.new(packed.outputs["Color"], split.inputs["Color"])
    tree.links.new(split.outputs["Green"], bsdf.inputs["Roughness"])
    tree.links.new(split.outputs["Blue"], bsdf.inputs["Metallic"])
    # The exporter finds occlusion in a glTF Settings group's Occlusion.
    group = bpy.data.node_groups.get("glTF Material Output")
    if group is None:
        group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        group.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    settings = tree.nodes.new("ShaderNodeGroup")
    settings.node_tree = group
    tree.links.new(split.outputs["Red"], settings.inputs["Occlusion"])
    mat.use_backface_culling = not two_sided
    for key, value in extras.items():
        mat[key] = value
    return mat


def mesh_object(name: str, vertices, faces, uvs, mat, smooth=True, normals=None):
    """An object from `vertices` (engine units, Blender's Z up), `faces`
    (lists of corner indices) and `uvs` (one per face corner, flattened)."""
    bpy = blender()
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    layer = mesh.uv_layers.new(name="UVMap")
    for i, uv in enumerate(uvs):
        layer.data[i].uv = uv
    mesh.materials.append(mat)
    for polygon in mesh.polygons:
        polygon.use_smooth = smooth
    mesh.validate()
    if normals is not None:
        # Shading normals of the caller's own (cards lit as the surface
        # they stand on, not as their own thin faces).
        mesh.normals_split_custom_set_from_vertices(normals)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def joined(target, other):
    """Joins `other` into `target` (one object, both materials)."""
    bpy = blender()
    for o in bpy.context.scene.objects:
        o.select_set(o in (target, other))
    bpy.context.view_layer.objects.active = target
    bpy.ops.object.join()
    return target


class Builder:
    """Gathers one object's corners, faces and UVs."""

    def __init__(self):
        self.vertices, self.faces, self.uvs = [], [], []
        # Optional shading normals, one per vertex (`None`: the faces').
        self.normals = None

    def grid(self, rows, uv_of, flip=False):
        """A strip of quads from `rows` (lists of points, the same length),
        `uv_of(row, column)` giving each corner's UV; `flip` turns the
        faces the other way (rows running outward round a centre face
        down otherwise)."""
        base = len(self.vertices)
        width = len(rows[0])
        for r, row in enumerate(rows):
            self.vertices.extend(row)
        for r in range(len(rows) - 1):
            for c in range(width - 1):
                a = base + r * width + c
                quad = [a, a + 1, a + width + 1, a + width]
                corners = [(0, 0), (0, 1), (1, 1), (1, 0)]
                if flip:
                    quad, corners = quad[::-1], corners[::-1]
                self.faces.append(quad)
                self.uvs.extend(uv_of(r + dr, c + dc) for dr, dc in corners)

    def add_object(self, name, mat, smooth=True):
        return mesh_object(name, self.vertices, self.faces, self.uvs, mat, smooth, self.normals)


def vec(x, y, z):
    return (x, y, z)


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def scale(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def frond(builder, rect, length, yaw, rise, droop, roll, segments, rng, base=(0, 0, 0), widen=1.2, curve=1.4, taper=0.0):
    """One fern frond: a card `length` units long along a curve that leaves
    the crown at `rise` radians above level and bends down by `droop` by
    its tip, folded a little along its midrib, its picture `rect`. `curve`
    1 bends it evenly along its length; more keeps the bend to its tip.
    `taper` narrows it toward its tip (0.9: to a tenth of its width)."""
    u0, u1, v0, v1 = rect
    aspect = (u1 - u0) / (v1 - v0)
    # A touch wider than the picture: the leaflets spread flatter than the
    # scan was photographed, and a frond seen from above reads fuller.
    width = length * aspect * widen
    forward = (math.cos(yaw), math.sin(yaw), 0.0)
    side = (-math.sin(yaw), math.cos(yaw), 0.0)
    point = base
    rows = []
    step = length / segments
    for i in range(segments + 1):
        t = i / segments
        angle = rise - droop * t**curve
        direction = add(scale(forward, math.cos(angle)), (0.0, 0.0, math.sin(angle)))
        # The card's sideways axis tilts with the roll, so fronds aren't all flat.
        tilt = roll * (0.4 + 0.6 * t)
        across = add(scale(side, math.cos(tilt)), (0.0, 0.0, math.sin(tilt)))
        up = (
            direction[1] * across[2] - direction[2] * across[1],
            direction[2] * across[0] - direction[0] * across[2],
            direction[0] * across[1] - direction[1] * across[0],
        )
        half = width / 2 * (1 - taper * t * t)
        # Arched across, the leaflets falling away from the midrib to
        # their tips (the engine shots, 2026-12-24: flat cards), so the
        # light runs across each frond.
        rows.append(
            [
                add(add(point, scale(across, half * x)), scale(up, half * 0.38 * (1 - x * x) - half * 0.08 * abs(x)))
                for x in (-1.0, -0.5, 0.0, 0.5, 1.0)
            ]
        )
        point = add(point, scale(direction, step))

    def uv_of(r, c):
        t = r / segments
        return (u0 + (u1 - u0) * c / 4, v0 + (v1 - v0) * t)

    builder.grid(rows, uv_of)


def fern(name, maps, rects, size, fronds, seed):
    """A fern's crown: fronds round it, the inner ones shorter and more
    upright, in three levels of detail (fewer fronds and segments each)."""
    mat = material(
        "FernLeaves",
        maps,
        "fern",
        {"axcenity_sway": 0.45, "axcenity_flutter": 0.05, "axcenity_translucency": 0.45},
    )
    objects = []
    for level, (keep, segments) in enumerate([(1.0, 8), (0.65, 4), (0.4, 2)]):
        rng = random.Random(seed)
        builder = Builder()
        count = max(4, round(fronds * keep))
        for i in range(fronds):
            yaw = i / fronds * math.tau + rng.uniform(-0.25, 0.25)
            inner = rng.random()
            length = size * rng.uniform(0.7, 1.0) * (1.0 - 0.3 * inner)
            # A shuttlecock: fronds rise steeply from the crown and arch
            # over toward their tips (the round 10 shots: lying out flat,
            # they read as a star of cards).
            rise = math.radians(rng.uniform(42, 66) + 14 * inner)
            droop = math.radians(rng.uniform(60, 100) - 35 * inner)
            roll = rng.uniform(-0.5, 0.5)
            rect = rects[rng.randrange(len(rects))]
            if i % round(fronds / count) == 0 or level == 0:
                # The crown sits a little into the ground, so the fronds
                # spread from soil level instead of a bundle of stalks.
                frond(builder, rect, length, yaw, rise, droop, roll, segments, rng, base=(0, 0, -0.03 * UNITS_PER_METRE))
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def leaf_card(builder, rect, centre, length, yaw, curl, tilt, lift, cup=0.0, roll=0.0):
    """A leaf lying on the ground: a card folded along its midrib, its ends
    curled up by `curl`, its sides rolled up by `cup` (a dry leaf's edges
    curl in), tipped sideways by `roll`, `lift` above the ground. A cupped
    leaf gets five columns across so its rolled edges stay round."""
    u0, u1, v0, v1 = rect
    width = length * (v1 - v0) / (u1 - u0)
    along = (math.cos(yaw), math.sin(yaw), 0.0)
    across = (-math.sin(yaw), math.cos(yaw), 0.0)
    columns = 5 if cup > 0.5 else 3
    rows = []
    for r in range(3):
        a = r - 1.0  # -1, 0, 1 along the leaf
        row = []
        for c in range(columns):
            b = c / (columns - 1) * 2 - 1
            height = lift + curl * (a * a) * length * 0.25 + curl * 0.35 * abs(b) * width * 0.3
            height += cup * b * b * width * 0.45
            height += tilt * a * length * 0.5 + roll * b * width * 0.5
            # Rolled edges draw in towards the midrib.
            inward = 1 - 0.18 * cup * b * b
            point = add(
                add(centre, scale(along, a * length / 2)),
                scale(across, b * inward * width / 2),
            )
            row.append(add(point, (0.0, 0.0, height)))
        rows.append(row)

    def uv_of(r, c):
        return (u0 + (u1 - u0) * r / 2, v0 + (v1 - v0) * c / (columns - 1))

    builder.grid(rows, uv_of)


def litter(name, maps, cells, leaves, radius, seed, spread=1.3):
    """A blanket of fallen leaves, overlapping, thickest in its middle
    (`spread` above 1 gathers them there). The leaves laid first, at the
    bottom, are the older, damp dark ones; those on top are drier and
    paler. A quarter lie flat, the rest curl at their ends and roll up at
    their edges, so they catch the light at different angles. Near the rim
    they lie lower and flatter, so the drift fades into the ground instead
    of ending in a step. Three levels of detail, the far ones keeping the
    top leaves."""
    mat = material("Litter", maps, "litter", {})
    rng = random.Random(seed)
    looks = len(cells) // 8
    placed = []
    for i in range(leaves):
        layer = i / leaves
        reach = math.sqrt(rng.random()) ** spread
        distance = radius * reach
        angle = rng.uniform(0, math.tau)
        centre = (distance * math.cos(angle), distance * math.sin(angle), 0.0)
        # Old, damp leaves below; fresher, paler ones above.
        if layer < 0.4:
            look = rng.choice([looks - 1, looks - 1, looks - 2])
        else:
            # A quarter of the top leaves (about 15% of them all) are the
            # dry pale ones, which break up the brown from a distance.
            look = rng.choices([0, 1, 2, looks - 1], [25, 35, 25, 15])[0]
        shape = rng.random()
        if shape < 0.25:
            curl, cup = rng.uniform(0.05, 0.2), 0.0
        elif shape < 0.7:
            curl, cup = rng.uniform(0.3, 0.7), rng.uniform(0.1, 0.5)
        else:
            curl, cup = rng.uniform(0.6, 1.2), rng.uniform(0.6, 1.3)
        rim = max(0.0, (reach - 0.6) / 0.4)
        # Leaves 6 to 16 cm long, most of them oak-sized.
        length = rng.triangular(0.06, 0.16, 0.11) * UNITS_PER_METRE
        placed.append(
            dict(
                rect=cells[look * 8 + rng.randrange(8)],
                centre=centre,
                length=length,
                yaw=rng.uniform(0, math.tau),
                curl=curl * (1 - 0.6 * rim),
                tilt=rng.uniform(-0.12, 0.12),
                lift=(0.002 + 0.02 * layer * (1 - 0.8 * rim)) * UNITS_PER_METRE,
                cup=cup * (1 - 0.6 * rim),
                roll=rng.uniform(-0.15, 0.15),
            )
        )
    objects = []
    for level, share in enumerate([1.0, 0.5, 0.25]):
        builder = Builder()
        for i, leaf in enumerate(placed):
            # The far copies keep the top leaves (the last laid).
            if i >= len(placed) * (1 - share):
                leaf_card(builder, **leaf)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat, smooth=True))
    return objects


def moss(name, maps, rect, size, seed, stem="moss", aspect=1.0, solid=None, mounds=None):
    """A cushion of moss: a disc lifted into hummocks (clumps a few
    centimetres high, the way cushion moss grows), its rim cut out by the
    map, sunk a little at the edge so it meets the ground. Up close a
    second shell just above it shows scattered moss tips, which gives the
    cushion its velvet and softens its rim."""
    # A drift (`aspect` 2: twice as long as wide) has its own maps and
    # materials; `solid` (its map's solid part) keeps the hummocks off its
    # thinning edge.
    # `mounds` (dome, count, (radius range), (height range), in metres)
    # makes a low, close cushion instead: one broad dome with a few wide,
    # shallow swells (the round 9 shots: hummocks a few centimetres high
    # and across read as curled lettuce).
    look = {"moss": "Moss", "mossdrift": "MossDrift", "mosspale": "MossPale"}[stem]
    mat = material(look, maps, stem, {})
    velvet = material(f"{look}Tips", maps, f"{stem}fuzz", {})
    u0, u1, v0, v1 = rect
    rng = random.Random(seed)
    half = size / 2
    metre = UNITS_PER_METRE
    dome, count, radii, tops = mounds or (0.03, int(14 * size / metre / 0.7 / aspect) + 6, (0.04, 0.10), (0.02, 0.055))
    clumps = [
        (
            rng.uniform(-0.8, 0.8) * half,
            rng.uniform(-0.8, 0.8) * half / aspect,
            rng.uniform(*radii) * metre,
            rng.uniform(*tops) * metre,
        )
        for _ in range(count)
    ]

    def height(x, y):
        d = math.hypot(x, y * aspect) / half
        lift = max(0.0, 1 - d * d) * dome * metre
        for cx, cy, radius, top in clumps:
            r = math.hypot(x - cx, y - cy) / radius
            if r < 1:
                lift += top * (1 - r * r) ** 2
        if solid is not None:
            # Only the solid middle is lifted; the tufts lie low.
            h, w = solid.shape
            row = min(h - 1, max(0, int((y * aspect / size + 0.5) * (h - 1))))
            col = min(w - 1, max(0, int((x / size + 0.5) * (w - 1))))
            lift *= 0.25 + 0.75 * float(solid[row, col])
        # Sinks at the rim so no edge shows against the ground.
        return lift * min(1.0, (1 - d) * 4) - 0.004 * metre

    objects = []
    for level, cells in enumerate([22, 10, 4]):
        builder = Builder()
        rows = []
        down = max(2, round(cells / aspect))
        for r in range(down + 1):
            row = []
            for c in range(cells + 1):
                x = (c / cells - 0.5) * size
                y = (r / down - 0.5) * size / aspect
                row.append((x, y, height(x, y)))
            rows.append(row)

        def uv_of(r, c):
            return (u0 + (u1 - u0) * c / cells, v0 + (v1 - v0) * r / down)

        builder.grid(rows, uv_of)
        suffix = "" if level == 0 else f"_LOD{level}"
        cushion = builder.add_object(f"{name}{suffix}", mat)
        # The tips' shell is part of the same object at every level, so
        # each copy has both materials (copies match the full one by
        # material).
        shell = Builder()
        shell.grid([[(x, y, z + 0.006 * metre) for x, y, z in row] for row in rows], uv_of)
        joined(cushion, shell.add_object(f"{name}Tips{suffix}", velvet))
        objects.append(cushion)
    return objects


def cushion_maps(src: Path, out: Path):
    """A cushion moss's maps: its shaded inside (Moss 002's photograph,
    dark olive) and two tiling layers of shoot tips, each a little star of
    pointed leaves a couple of millimetres across, the inner layer close
    and the outer one scattered, so together they read as a soft, fine pile
    (the round 10 shots: the photographed patch read as lettuce)."""
    folder = src / "Moss002"
    rgb = load(folder / "Moss002_1K-JPG_Color.jpg", size=(512, 512))
    normal = load(folder / "Moss002_1K-JPG_NormalGL.jpg", size=(512, 512))
    ao = load(folder / "Moss002_1K-JPG_AmbientOcclusion.jpg", "L", (512, 512))
    save_png(out / "cushion_color.png", graded(rgb, (70, 92, 34)))
    save_jpg(out / "cushion_normal.jpg", normal)
    save_jpg(out / "cushion_orm.jpg", orm(ao * 0.6 + 0.2, np.full_like(ao, 0.9)))
    size, over = 512, 3
    flat = np.zeros((size, size, 3), np.float32)
    flat[..., :] = (0.5, 0.5, 1.0)
    for stem, count, seed in (("cushiontips", 260, 5), ("cushionfuzz", 120, 6)):
        rng = random.Random(seed)
        big = size * over
        colour = Image.new("RGB", (big, big), (60, 80, 30))
        alpha = Image.new("L", (big, big), 0)
        paint, cut = ImageDraw.Draw(colour), ImageDraw.Draw(alpha)
        for _ in range(count):
            cx, cy = rng.uniform(0, big), rng.uniform(0, big)
            reach = rng.uniform(26, 44) * over
            # Yellow-green where the shoot catches the light, olive inside.
            light = rng.uniform(0.0, 1.0)
            tip = (int(124 + 30 * light), int(146 + 22 * light), int(84 + 22 * light))
            base = (int(84 + 16 * light), int(116 + 18 * light), 40)
            spikes = rng.randint(6, 9)
            turn = rng.uniform(0, math.tau)
            for k in range(spikes):
                a = turn + k / spikes * math.tau + rng.uniform(-0.25, 0.25)
                length = reach * rng.uniform(0.6, 1.0)
                width = length * 0.13
                for dx in (-big, 0, big):
                    for dy in (-big, 0, big):
                        x, y = cx + dx, cy + dy
                        if not (-reach < x < big + reach and -reach < y < big + reach):
                            continue
                        end = (x + math.cos(a) * length, y + math.sin(a) * length)
                        sx, sy = -math.sin(a) * width, math.cos(a) * width
                        leaf = [(x + sx, y + sy), end, (x - sx, y - sy)]
                        paint.polygon(leaf, fill=base)
                        paint.line([(x, y), end], fill=tip, width=max(1, int(width * 0.6)))
                        cut.polygon(leaf, fill=255)
        colour = colour.resize((size, size), Image.LANCZOS)
        alpha = alpha.resize((size, size), Image.LANCZOS)
        c = np.asarray(colour, np.float32) / 255.0
        a = np.where(np.asarray(alpha, np.float32) / 255.0 > 0.45, 1.0, 0.0)
        save_png(out / f"{stem}_color.png", bleed(c, a, 6), a)
        save_jpg(out / f"{stem}_normal.jpg", flat)
        save_jpg(out / f"{stem}_orm.jpg", orm(np.ones((size, size), np.float32), np.full((size, size), 0.92, np.float32)))
    # A tuft of shoots standing out of the pile, for the cushion's spiky
    # outline: narrow, pointed, fanning out, pale at their tips.
    big, rng = 256 * over, random.Random(7)
    colour = Image.new("RGB", (big, big), (60, 90, 28))
    alpha = Image.new("L", (big, big), 0)
    paint, cut = ImageDraw.Draw(colour), ImageDraw.Draw(alpha)
    for k in range(11):
        a = math.radians(-40 + 80 * (k + rng.uniform(0.2, 0.8)) / 11)
        length = big * rng.uniform(0.7, 0.95)
        width = big * 0.04
        x0, y0 = big / 2 + rng.uniform(-0.08, 0.08) * big, big
        steps = 12
        for i in range(steps):
            f0, f1 = i / steps, (i + 1) / steps
            p0 = (x0 + math.sin(a) * length * f0, y0 - math.cos(a) * length * f0)
            p1 = (x0 + math.sin(a) * length * f1, y0 - math.cos(a) * length * f1)
            w0, w1 = width * (1 - f0 * 0.9), width * (1 - f1 * 0.9)
            nx, ny = math.cos(a), math.sin(a)
            quad = [(p0[0] - nx * w0, p0[1] - ny * w0), (p1[0] - nx * w1, p1[1] - ny * w1), (p1[0] + nx * w1, p1[1] + ny * w1), (p0[0] + nx * w0, p0[1] + ny * w0)]
            g = f1 ** 1.5
            paint.polygon(quad, fill=(int(86 + 60 * g), int(112 + 54 * g), int(52 + 50 * g)))
            cut.polygon(quad, fill=255)
    c = np.asarray(colour.resize((256, 256), Image.LANCZOS), np.float32) / 255.0
    a = np.where(np.asarray(alpha.resize((256, 256), Image.LANCZOS), np.float32) / 255.0 > 0.45, 1.0, 0.0)
    save_png(out / "cushionshoots_color.png", bleed(c, a, 6), a)
    save_jpg(out / "cushionshoots_normal.jpg", flat[:256, :256])
    save_jpg(out / "cushionshoots_orm.jpg", orm(np.ones((256, 256), np.float32), np.full((256, 256), 0.9, np.float32)))


def cushion(name, maps, radius, height, seed):
    """A cushion of moss, the way Leucobryum and Dicranum grow on a forest
    floor: one rounded dome, a little uneven, its rim tucked into the
    ground, covered in a pile of shoot tips (shells of the tip layers just
    above it: the close one twice, then the scattered one, so the pile is
    dense inside and thins outward). The far copies keep fewer shells."""
    metre = UNITS_PER_METRE
    inside = material("MossCushion", maps, "cushion", {}, cut_out=False)
    tips = material("MossCushionTips", maps, "cushiontips", {})
    fuzz = material("MossCushionFuzz", maps, "cushionfuzz", {})
    shoots = material("MossCushionShoots", maps, "cushionshoots", {}, two_sided=False)
    rng = random.Random(seed)
    # The rim wanders, and a few broad swells keep the dome from a bowl.
    waves = [(k, rng.uniform(-0.07, 0.07), rng.uniform(0, math.tau)) for k in range(2, 7)]
    swells = [(rng.uniform(0, math.tau), rng.uniform(0.2, 0.7), rng.uniform(0.25, 0.45), rng.uniform(-0.12, 0.15)) for _ in range(4)]
    tile = 0.045 * metre  # one tip picture covers 4.5 cm

    def point(t, a):
        """The dome at `t` (0 middle, 1 rim) and angle `a`, with its normal."""
        edge = radius * (1 + sum(amp * math.cos(k * a + phase) for k, amp, phase in waves))
        r = t * edge
        x, y = r * math.cos(a), r * math.sin(a)
        lift = 1.0
        for sa, sr, size, amp in swells:
            d = math.hypot(x - sr * radius * math.cos(sa), y - sr * radius * math.sin(sa)) / (size * radius)
            if d < 1:
                lift += amp * (1 - d * d) ** 2
        # A ball pressed into the ground: steep sides, tucked in at the foot.
        z = height * lift * (max(0.0, 1 - t * t) ** 0.5 * 1.15 - 0.15)
        return (x, y, z)

    def normal(t, a):
        e = 0.01
        p = point(t, a)
        pt = point(min(1.0, t + e), a)
        pa = point(max(t, 0.02), a + e)
        u = tuple(pt[i] - p[i] for i in range(3))
        v = tuple(pa[i] - p[i] for i in range(3))
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        length = math.sqrt(sum(c * c for c in n)) or 1.0
        n = tuple(c / length for c in n)
        return n if n[2] >= 0 else tuple(-c for c in n)

    objects = []
    for level, (rings, sectors, shells) in enumerate([(12, 36, 4), (7, 20, 2), (4, 12, 1)]):
        def rows(lift, shift=(0.0, 0.0)):
            grid = []
            for i in range(rings + 1):
                t = max(i / rings, 0.02)
                row = []
                for j in range(sectors + 1):
                    a = j / sectors * math.tau
                    p, n = point(t, a), normal(t, a)
                    row.append(add(p, scale(n, lift)))
                grid.append(row)
            return grid

        base = rows(0.0)

        def planar(grid, shift):
            # Measured along the dome from its middle, so the pictures
            # don't stretch down its steep sides.
            arcs = []
            for c in range(sectors + 1):
                run, column = 0.0, [0.0]
                for r in range(1, rings + 1):
                    a, b = grid[r - 1][c], grid[r][c]
                    run += math.sqrt(sum((a[i] - b[i]) ** 2 for i in range(3)))
                    column.append(run)
                arcs.append(column)

            def uv(r, c):
                angle = c / sectors * math.tau
                s = arcs[c][r] / tile
                return (s * math.cos(angle) + shift[0], s * math.sin(angle) + shift[1])

            return uv

        builder = Builder()
        # Faces up and out: the dome's rows run outward round its middle.
        builder.grid(base, planar(base, (0.0, 0.0)), flip=True)
        suffix = "" if level == 0 else f"_LOD{level}"
        cushion_object = builder.add_object(f"{name}{suffix}", inside)
        layers = [(0.005, tips), (0.011, tips), (0.017, fuzz), (0.023, fuzz)]
        if shells == 2:
            layers = [(0.008, tips), (0.018, fuzz)]
        elif shells == 1:
            layers = [(0.01, tips)]
        for k, (lift, mat) in enumerate(layers):
            shell = rows(lift * metre)
            layer = Builder()
            layer.grid(shell, planar(shell, (rng.uniform(0, 1), rng.uniform(0, 1))), flip=True)
            joined(cushion_object, layer.add_object(f"{name}Shell{k}{suffix}", mat))
        # Tufts of shoots standing out of the pile, two crossed cards each,
        # leaning out along the dome: they give it its spiky outline.
        tufts = Builder()
        tufts.normals = []
        place = random.Random(seed + 1)
        # Many short tufts (the engine shots, 2026-12-25: 3 to 5 cm
        # shoots made the cushion read as a grass tuft).
        count = [560, 220, 0][level]
        for _ in range(count):
            t = math.sqrt(place.uniform(0.0, 0.97))
            a = place.uniform(0, math.tau)
            p, n = point(t, a), normal(t, a)
            lean = (place.uniform(-0.35, 0.35), place.uniform(-0.35, 0.35), 0.0)
            up = scale(add(n, lean), 1.0 / math.sqrt(sum(c * c for c in add(n, lean))))
            tall = place.uniform(0.014, 0.024) * metre * (1.4 if level else 1.0)
            wide = tall * 1.3
            foot = add(p, scale(up, 0.004 * metre))
            turn = place.uniform(0, math.pi)
            for cross in (0.0, math.pi / 2):
                ax = (math.cos(turn + cross), math.sin(turn + cross), 0.0)
                # Across, kept square to the tuft's own lean.
                dot = sum(ax[i] * up[i] for i in range(3))
                ax = add(ax, scale(up, -dot))
                length = math.sqrt(sum(c * c for c in ax)) or 1.0
                ax = scale(ax, wide / 2 / length)
                top = add(foot, scale(up, tall))
                rows = [[add(foot, scale(ax, -1)), add(foot, ax)], [add(top, scale(ax, -1)), add(top, ax)]]
                # Built facing both ways, each side lit mostly as the dome
                # under it, leant toward its own face so it's never lit
                # from behind the way it's seen: a two-sided card's back
                # is lit with its normal turned into the dome, and one
                # lit only as the dome went black where it faced away.
                face = (
                    ax[1] * up[2] - ax[2] * up[1],
                    ax[2] * up[0] - ax[0] * up[2],
                    ax[0] * up[1] - ax[1] * up[0],
                )
                face = scale(face, 1.0 / (math.sqrt(sum(c * c for c in face)) or 1.0))
                for flip, side in ((False, 1.0), (True, -1.0)):
                    lit = add(n, scale(face, 0.5 * side))
                    lit = scale(lit, 1.0 / (math.sqrt(sum(c * c for c in lit)) or 1.0))
                    tufts.grid(rows, lambda r, c: (c, r), flip=flip)
                    tufts.normals.extend([lit] * 4)
        if count:
            joined(cushion_object, tufts.add_object(f"{name}Tufts{suffix}", shoots))
        objects.append(cushion_object)
    return objects


def twig_maps(src: Path, out: Path):
    """Bark for the twigs: the tree textures' mossy Bark 016 set, made
    small (a twig is a centimetre across) and graded to the weathered
    grey-brown of dead wood that has lain a winter. A twig's faces take
    the first quarter of the map across (`twig`), round its girth, so that
    quarter is shaded by where the face looks: soil-dark and damp under
    the twig, a green film of moss along its top."""
    trees = HERE.parent / "trees" / "textures"
    color = graded(load(trees / "bark_mossy_color.jpg", size=(512, 512)), (130, 112, 88))
    x = np.arange(512)
    angle = (x % 128) / 128 * math.tau
    under = np.clip(-np.sin(angle), 0, 1)[None, :, None] ** 1.5
    top = np.clip(np.sin(angle), 0, 1)[None, :, None] ** 3
    soil = np.array([0.18, 0.13, 0.09])
    moss = np.array([0.36, 0.42, 0.16])
    color = color * (1 - 0.6 * under) + soil * 0.6 * under
    color = color * (1 - 0.3 * top) + moss * 0.3 * top
    save_png(out / "twig_color.png", np.clip(color, 0, 1))
    for kind in ("normal", "orm"):
        image = Image.open(trees / f"bark_mossy_{kind}.jpg").convert("RGB").resize((512, 512), Image.LANCZOS)
        image.save(out / f"twig_{kind}.jpg", quality=90)


FINE = 8  # a twig's path is laid out in this many steps at every level


def twig(builder, start, yaw, length, radius, sides, segments, seed, bend, sink=True):
    """One twig lying on the ground: a tapering, knobbly tube along a
    crooked line, resting on its own thickness and lifted a little in the
    middle, its ends pressed into the soil (`sink`) so it lies in the
    litter rather than on it. Its path and knobs come from `seed` in
    `FINE` steps whatever `segments` (which divides it) is, so the levels
    of detail lie in the same place. Returns points along it for forks."""
    rng = random.Random(seed)
    path = [(start[0], start[1], yaw)]
    heading = yaw
    for _ in range(FINE):
        x, y, _ = path[-1]
        x += math.cos(heading) * length / FINE
        y += math.sin(heading) * length / FINE
        heading += rng.uniform(-bend, bend)
        path.append((x, y, heading))
    knobs = {rng.randrange(1, FINE) for _ in range(3)}
    rows = []
    points = []
    for i in range(segments + 1):
        t = i / segments
        fine = i * FINE // segments
        x, y, heading = path[fine]
        r = radius * (1 - 0.7 * t)
        if fine in knobs:
            r *= 1.3
        z = r + math.sin(t * math.pi) * length * 0.04
        if sink:
            z -= r * 1.2 * (1 - math.sin(t * math.pi)) ** 4
        ring = []
        for k in range(sides + 1):
            a = k / sides * math.tau
            # A little out of round, as dry wood is.
            wobble = 1 + 0.08 * math.sin(3 * a + fine)
            ring.append(
                (
                    x - math.sin(heading) * math.cos(a) * r * wobble,
                    y + math.cos(heading) * math.cos(a) * r * wobble,
                    z + math.sin(a) * r * wobble,
                )
            )
        rows.append(ring)
    for fine in range(1, FINE):
        x, y, heading = path[fine]
        points.append((x, y, heading, radius * (1 - 0.7 * fine / FINE)))

    def uv_of(row, column):
        return (column / sides * 0.25, row / segments * length / (0.3 * UNITS_PER_METRE))

    builder.grid(rows, uv_of)
    return points


def twigs(name, maps, count, radius, seed):
    """Fallen twigs: thin, crooked and knobbly, forked once or twice, with
    a short snapped stub or two, the size of what a broadleaf wood drops
    every winter (sticks and branches are the Rocks and wood pieces')."""
    mat = material("Twig", maps, "twig", {}, cut_out=False)
    metre = UNITS_PER_METRE
    layout = random.Random(seed)
    laid = []
    for j in range(count):
        d = radius * math.sqrt(layout.random())
        a = layout.uniform(0, math.tau)
        length = layout.uniform(0.2, 0.5) * metre
        branches = []
        for b in range(layout.choice([1, 1, 2])):
            branches.append(
                (
                    layout.randrange(len(range(1, FINE))),
                    layout.choice([-1, 1]) * layout.uniform(0.4, 0.8),
                    length * layout.uniform(0.25, 0.5),
                    False,
                )
            )
        for b in range(layout.choice([1, 2])):
            # A snapped side shoot: short, pointing up and out of the litter.
            branches.append(
                (
                    layout.randrange(len(range(1, FINE))),
                    layout.choice([-1, 1]) * layout.uniform(0.6, 1.2),
                    layout.uniform(0.02, 0.05) * metre,
                    True,
                )
            )
        laid.append(
            dict(
                start=(math.cos(a) * d, math.sin(a) * d),
                yaw=layout.uniform(0, math.tau),
                length=length,
                thick=layout.uniform(0.004, 0.009) * metre,
                seed=seed * 100 + j,
                branches=branches,
            )
        )
    objects = []
    for level, (sides, segments, forks) in enumerate([(6, 8, True), (4, 4, True), (3, 2, False)]):
        builder = Builder()
        for twig_of in laid:
            points = twig(
                builder, twig_of["start"], twig_of["yaw"], twig_of["length"], twig_of["thick"],
                sides, segments, twig_of["seed"], 0.25,
            )
            if not forks:
                continue
            for n, (at, side, fork_length, stub) in enumerate(twig_of["branches"]):
                if stub and level > 0:
                    continue
                x, y, heading, r = points[at]
                twig(
                    builder, (x, y), heading + side, fork_length, r * (0.6 if stub else 0.8),
                    sides, 2 if stub else segments // 2, twig_of["seed"] * 10 + n, 0.3, sink=not stub,
                )
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def seedling(name, maps, cells, stalk, height, leaves, seed):
    """An oak seedling: a thin stem with young leaves along its top half,
    each on its own short stalk, turning round the stem."""
    mat = material(
        "SeedlingLeaves",
        maps,
        "seedling",
        {"axcenity_sway": 0.7, "axcenity_flutter": 0.04, "axcenity_translucency": 0.5},
    )
    objects = []
    for level, (keep, sides) in enumerate([(1.0, 4), (0.6, 3), (0.4, 3)]):
        rng = random.Random(seed)
        builder = Builder()
        lean = (rng.uniform(-0.08, 0.08), rng.uniform(-0.08, 0.08))
        radius = 0.0025 * UNITS_PER_METRE
        stem_rows = []
        for r in range(3):
            t = r / 2
            centre = (lean[0] * t * height, lean[1] * t * height, t * height)
            ring = []
            for s in range(sides + 1):
                a = s / sides * math.tau
                ring.append(add(centre, (radius * (1 - 0.6 * t) * math.cos(a), radius * (1 - 0.6 * t) * math.sin(a), 0)))
            stem_rows.append(ring)
        su0, su1, sv0, sv1 = stalk
        builder.grid(stem_rows, lambda r, c: (su0 + (su1 - su0) * c / sides, sv0 + (sv1 - sv0) * r / 2))
        count = max(2, round(leaves * keep))
        for i in range(count):
            t = 0.45 + 0.55 * (i + 0.5) / count
            at = (lean[0] * t * height, lean[1] * t * height, t * height)
            yaw = i * 2.4 + rng.uniform(-0.3, 0.3)
            rect = cells[rng.randrange(len(cells))]
            u0, u1, v0, v1 = rect
            length = rng.uniform(0.06, 0.09) * UNITS_PER_METRE * (1.25 - 0.3 * t)
            width = length * (u1 - u0) / (v1 - v0)
            # Held out nearly flat, as a first-year oak's leaves are.
            rise = math.radians(rng.uniform(8, 30))
            forward = (math.cos(yaw) * math.cos(rise), math.sin(yaw) * math.cos(rise), math.sin(rise))
            across = (-math.sin(yaw), math.cos(yaw), 0.0)
            rows = []
            for r in range(3):
                f = r / 2
                droop = (0.0, 0.0, -0.25 * length * f * f)
                centre = add(add(at, scale(forward, f * length)), droop)
                rows.append(
                    [
                        add(centre, scale(across, -width / 2)),
                        add(centre, (0, 0, width * 0.12)),
                        add(centre, scale(across, width / 2)),
                    ]
                )
            builder.grid(rows, lambda r, c, rect=rect: (rect[0] + (rect[1] - rect[0]) * c / 2, rect[2] + (rect[3] - rect[2]) * r / 2))
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def wood_sorrel_maps(out: Path):
    """Wood sorrel's pictures, drawn: a heart-shaped leaflet (wide at its
    notched tip, narrow at its foot, a paler midrib), a white petal with
    lilac veins, and along the bottom its stalks' pinkish green (the round
    10 shots: the scanned clump read as tiny cards on long stalks)."""
    size, over = 512, 4
    big = size * over
    cell = big // 2
    colour = Image.new("RGB", (big, big), (86, 112, 50))
    alpha = Image.new("L", (big, big), 0)
    paint, cut = ImageDraw.Draw(colour), ImageDraw.Draw(alpha)
    # The leaflet, foot at the cell's bottom middle, notch at the top.
    r = cell * 0.27
    lobes = [(cell * 0.5 - r * 0.78, cell * 0.36), (cell * 0.5 + r * 0.78, cell * 0.36)]
    shape = [(cell * 0.5, cell * 0.97), (cell * 0.5 - r * 1.62, cell * 0.42), (cell * 0.5 + r * 1.62, cell * 0.42)]
    for draw, fill in ((paint, (86, 128, 44)), (cut, 255)):
        for x, y in lobes:
            draw.ellipse([x - r, y - r, x + r, y + r], fill=fill)
        draw.polygon(shape, fill=fill)
    paint.line([(cell * 0.5, cell * 0.97), (cell * 0.5, cell * 0.22)], fill=(112, 150, 66), width=3 * over)
    # The petal, foot at the bottom middle of the next cell.
    px = cell
    petal = [(px + cell * 0.5, cell * 0.97)]
    for i in range(21):
        a = math.pi * i / 20
        petal.append((px + cell * 0.5 - math.cos(a) * cell * 0.32, cell * 0.42 - math.sin(a) * cell * 0.34))
    paint.polygon(petal, fill=(238, 234, 236))
    cut.polygon(petal, fill=255)
    for k in range(-2, 3):
        paint.line([(px + cell * 0.5, cell * 0.95), (px + cell * 0.5 + k * cell * 0.08, cell * 0.25)], fill=(196, 168, 206), width=2 * over)
    paint.rectangle([0, int(0.95 * big), big, big], fill=(116, 112, 64))
    cut.rectangle([0, int(0.95 * big), big, big], fill=255)
    c = np.asarray(colour.resize((size, size), Image.LANCZOS), np.float32) / 255.0
    a = np.asarray(alpha.resize((size, size), Image.LANCZOS), np.float32) / 255.0
    rim = np.asarray(Image.fromarray((a * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(6)), np.float32) / 255.0
    c = c * (0.85 + 0.15 * rim[..., None])
    a = np.where(a > 0.5, 1.0, 0.0)
    save_png(out / "woodsorrel_color.png", bleed(c, a, 6), a)
    flat = np.zeros((size, size, 3), np.float32)
    flat[..., :] = (0.5, 0.5, 1.0)
    save_jpg(out / "woodsorrel_normal.jpg", flat)
    save_jpg(out / "woodsorrel_orm.jpg", orm(np.ones((size, size), np.float32), np.full((size, size), 0.76, np.float32)))


def wood_sorrel(name, maps, plants, radius, seed, flowers):
    """Wood sorrel as it carpets a wood's floor: a patch of small plants,
    each a few leaves on thin stalks a hand high, each leaf three heart
    shaped leaflets folded along their midribs and drooping like a half
    shut umbrella, and here and there a white, lilac-veined flower on a
    stalk of its own. Far copies keep fewer plants, each a little bigger."""
    mat = material("SorrelLeaves", maps, "woodsorrel", {"axcenity_sway": 0.6, "axcenity_flutter": 0.03, "axcenity_translucency": 0.5})
    metre = UNITS_PER_METRE
    stalk_uv = (0.1, 0.9)

    def frame(direction):
        d = direction
        helper = (1.0, 0.0, 0.0) if abs(d[0]) < 0.9 else (0.0, 1.0, 0.0)
        side = (d[1] * helper[2] - d[2] * helper[1], d[2] * helper[0] - d[0] * helper[2], d[0] * helper[1] - d[1] * helper[0])
        n = math.sqrt(sum(c * c for c in side))
        return scale(side, 1 / n)

    def card(builder, foot, forward, across, length, width, fold, droop, rect):
        u0, u1, v0, v1 = rect
        up = (
            forward[1] * across[2] - forward[2] * across[1],
            forward[2] * across[0] - forward[0] * across[2],
            forward[0] * across[1] - forward[1] * across[0],
        )
        rows = []
        for r in range(3):
            f = r / 2
            centre = add(add(foot, scale(forward, f * length)), scale(up, -droop * length * f * f))
            rows.append([
                add(add(centre, scale(across, -width / 2)), scale(up, -fold * width)),
                centre,
                add(add(centre, scale(across, width / 2)), scale(up, -fold * width)),
            ])
        builder.grid(rows, lambda r, c: (u0 + (u1 - u0) * c / 2, v0 + (v1 - v0) * r / 2))

    leaflet, petal = (0.0, 0.5, 0.5, 1.0), (0.5, 1.0, 0.5, 1.0)
    objects = []
    for level, (share, grow) in enumerate([(1.0, 1.0), (0.5, 1.3), (0.25, 1.7)]):
        rng = random.Random(seed)
        builder = Builder()
        for p in range(plants):
            distance = radius * math.sqrt(rng.random())
            angle = rng.uniform(0, math.tau)
            base = (distance * math.cos(angle), distance * math.sin(angle), -0.003 * metre)
            leaves = rng.randint(6, 9)
            bloom = p < flowers
            if p >= max(2, round(plants * share)):
                continue
            for k in range(leaves + (1 if bloom else 0)):
                is_flower = bloom and k == leaves
                yaw = rng.uniform(0, math.tau)
                # Each leaf on its own stalk from the creeping stem below,
                # all held at about one height: a low, flat carpet with
                # gaps (the coordinator's look at round 1: stacks).
                creep = rng.uniform(0.01, 0.06) * metre
                foot = add(base, (creep * math.cos(yaw), creep * math.sin(yaw), 0.0))
                lean = math.radians(rng.uniform(0, 14))
                # Lower toward the patch's edge, so its rim leaves sit near the ground.
                edge = distance / radius
                tall = rng.uniform(0.035, 0.05) * metre * (1.3 if is_flower else 1.0) * (1.0 - 0.45 * edge * edge)
                points = []
                for i in range(5):
                    t = i / 4
                    # Thin stalks bow outward as they rise.
                    reach = math.sin(lean) * tall * t * t
                    points.append(add(foot, (reach * math.cos(yaw), reach * math.sin(yaw), math.cos(lean) * tall * t)))
                if level < 2:
                    tube(builder, points, [0.0011 * metre] * 5, 3, stalk_uv, 0.04 / tall)
                top = points[-1]
                if is_flower:
                    # Five petals in a shallow cup, facing out and up.
                    face = (math.sin(lean) * math.cos(yaw), math.sin(lean) * math.sin(yaw), math.cos(lean))
                    across0 = frame(face)
                    other = (
                        face[1] * across0[2] - face[2] * across0[1],
                        face[2] * across0[0] - face[0] * across0[2],
                        face[0] * across0[1] - face[1] * across0[0],
                    )
                    for j in range(5):
                        a = j / 5 * math.tau
                        out_dir = add(scale(across0, math.cos(a)), scale(other, math.sin(a)))
                        forward = add(scale(out_dir, 0.8), scale(face, 0.6))
                        n = math.sqrt(sum(c * c for c in forward))
                        forward = scale(forward, 1 / n)
                        side = add(scale(across0, -math.sin(a)), scale(other, math.cos(a)))
                        size = rng.uniform(0.008, 0.011) * metre * grow
                        card(builder, top, forward, side, size, size * 0.7, 0.05, -0.1, petal)
                    continue
                # Three leaflets, folded along their midribs and drooping.
                spin = rng.uniform(0, math.tau)
                droop = rng.uniform(0.05, 0.3)
                for j in range(3):
                    a = spin + j / 3 * math.tau
                    out_dir = (math.cos(a), math.sin(a), 0.0)
                    forward = add(scale(out_dir, math.cos(droop)), (0.0, 0.0, -math.sin(droop) * 0.6 + 0.15))
                    n = math.sqrt(sum(c * c for c in forward))
                    forward = scale(forward, 1 / n)
                    side = (-math.sin(a), math.cos(a), 0.0)
                    length = rng.uniform(0.018, 0.025) * metre * grow
                    card(builder, top, forward, side, length, length * 1.05, rng.uniform(0.15, 0.35), 0.15, leaflet)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def tuft(name, maps, stem, rects, blades, height, seed, rise, droop, spread, extras, widen=1.0, far_widen=(1.0, 1.0), stems=0):
    """A tuft of grass blades from a foot `spread` units across, `blades`
    of them `height` units long at most (each 55 to 100% of it), leaving
    the foot between `rise` degrees (low, high) and bending down by `droop`
    degrees by their tips; three levels of detail with fewer blades and
    segments, the farther two's blades `far_widen` times as wide again, so
    a tuft drawn far off still reads as one. `stems` bare, dead stalks
    stand up among the blades, kinked, a few of them branched (the nearer
    two levels only)."""
    mat = material(f"{name}Blades", maps, stem, extras)
    stalk_mat = material(f"{name}Stalks", maps, "drystem", {"axcenity_sway": 0.4}, cut_out=False) if stems else None
    objects = []
    for level, (keep, segments) in enumerate([(1.0, 5), (0.5, 3), (0.3, 1)]):
        rng = random.Random(seed)
        builder = Builder()
        every = max(1, round(1 / keep))
        for i in range(blades):
            yaw = rng.uniform(0, math.tau)
            d = spread * math.sqrt(rng.random()) / 2
            base = (d * math.cos(yaw), d * math.sin(yaw), 0.0)
            length = height * rng.uniform(0.55, 1.0)
            up = math.radians(rng.uniform(*rise))
            bend = math.radians(rng.uniform(*droop))
            roll = rng.uniform(-0.6, 0.6)
            rect = rects[rng.randrange(len(rects))]
            if i % every == 0:
                wider = widen * (1.0, *far_widen)[level]
                frond(builder, rect, length, yaw, up, bend, roll, segments, rng, base, wider)
        suffix = "" if level == 0 else f"_LOD{level}"
        tuft_object = builder.add_object(f"{name}{suffix}", mat)
        if stems and level < 2:
            sticks = Builder()
            for i in range(stems):
                yaw = rng.uniform(0, math.tau)
                d = spread * 0.3 * math.sqrt(rng.random())
                foot = (d * math.cos(yaw), d * math.sin(yaw), 0.0)
                length = height * rng.uniform(0.6, 1.05)
                tilt = math.radians(rng.uniform(5, 35))
                points, radii = [foot], [0.0025 * UNITS_PER_METRE]
                heading = (math.sin(tilt) * math.cos(yaw), math.sin(tilt) * math.sin(yaw), math.cos(tilt))
                for k in range(3):
                    step = length / 3
                    kink = math.radians(rng.uniform(-18, 18))
                    heading = (heading[0] + math.sin(kink) * 0.5, heading[1] + math.cos(kink) * 0.2 * rng.uniform(-1, 1), heading[2])
                    n = math.sqrt(sum(c * c for c in heading))
                    heading = tuple(c / n for c in heading)
                    points.append(tuple(points[-1][j] + heading[j] * step for j in range(3)))
                    radii.append(0.0025 * UNITS_PER_METRE * (1 - (k + 1) / 3.5))
                if i % (1 + level) == 0:
                    tube(sticks, points, radii, 3, (0.0, 1.0), 1.0)
                    if rng.random() < 0.4:
                        # A side twig from the middle joint.
                        mid = points[2]
                        out_yaw = yaw + rng.uniform(0.6, 1.4) * rng.choice((-1, 1))
                        tip = (mid[0] + math.cos(out_yaw) * length * 0.3, mid[1] + math.sin(out_yaw) * length * 0.3, mid[2] + length * 0.2)
                        tube(sticks, [mid, tip], [radii[2] * 0.8, radii[2] * 0.3], 3, (0.0, 1.0), 1.0)
            tuft_object = joined(tuft_object, sticks.add_object(f"{name}Stalks{suffix}", stalk_mat))
        objects.append(tuft_object)
    return objects


def tube(builder, points, radii, sides, u_range=(0.0, 1.0), v_scale=1.0):
    """A tube through `points` (x, y, z), `radii` at each, `sides` round,
    its UVs across `u_range` round it and along it `v_scale` per unit."""
    rows = []
    run = 0.0
    lengths = [0.0]
    for a, b in zip(points, points[1:]):
        run += math.dist(a, b)
        lengths.append(run)
    for i, (point, r) in enumerate(zip(points, radii)):
        if i + 1 < len(points):
            d = [points[i + 1][k] - point[k] for k in range(3)]
        else:
            d = [point[k] - points[i - 1][k] for k in range(3)]
        n = math.sqrt(sum(c * c for c in d)) or 1.0
        d = [c / n for c in d]
        helper = (1.0, 0.0, 0.0) if abs(d[0]) < 0.9 else (0.0, 1.0, 0.0)
        side = (
            d[1] * helper[2] - d[2] * helper[1],
            d[2] * helper[0] - d[0] * helper[2],
            d[0] * helper[1] - d[1] * helper[0],
        )
        sn = math.sqrt(sum(c * c for c in side))
        side = [c / sn for c in side]
        other = (
            d[1] * side[2] - d[2] * side[1],
            d[2] * side[0] - d[0] * side[2],
            d[0] * side[1] - d[1] * side[0],
        )
        ring = []
        for k in range(sides + 1):
            a = k / sides * math.tau
            ring.append(
                tuple(point[j] + (side[j] * math.cos(a) + other[j] * math.sin(a)) * r for j in range(3))
            )
        rows.append(ring)
    u0, u1 = u_range
    builder.grid(rows, lambda row, column: (u0 + (u1 - u0) * column / sides, lengths[row] * v_scale))


def cattails(name, maps, rects, leaves, stalks, height, seed):
    """A stand of cattails: tall, stiff leaves (Grass Medium 02's blades
    drawn long) round a few stalks, each with its brown seed head two
    thirds of the way up and a thin spike above it."""
    leaf_mat = material(
        f"{name}Leaves", maps, "blades",
        {"axcenity_sway": 0.4, "axcenity_flutter": 0.08, "axcenity_translucency": 0.35},
    )
    stalk_mat = material(f"{name}Stalks", maps, "cattail", {"axcenity_sway": 0.3}, cut_out=False)
    # Only the blades photographed straight, their curled or split tips cut
    # off (the others' tips curl over in the picture itself), each leaf
    # narrowing to a point instead.
    def cut(rect, share):
        u0, u1, v0, v1 = rect
        return (u0, u1, v0, v1 - share * (v1 - v0))

    straight = [cut(rects[8], 0.14), cut(rects[8], 0.14), cut(rects[2], 0.2)]
    metre = UNITS_PER_METRE
    layout = random.Random(seed)
    heads = []
    for _ in range(stalks):
        a = layout.uniform(0, math.tau)
        d = layout.uniform(0, 0.12) * metre
        tall = height * layout.uniform(0.85, 1.05)
        lean = (layout.uniform(-0.04, 0.04) * tall, layout.uniform(-0.04, 0.04) * tall)
        heads.append(((d * math.cos(a), d * math.sin(a)), tall, lean))
    objects = []
    for level, (keep, segments, sides) in enumerate([(1.0, 8, 6), (0.5, 4, 4), (0.3, 2, 3)]):
        rng = random.Random(seed)
        leaf_builder = Builder()
        every = max(1, round(1 / keep))
        for i in range(leaves):
            yaw = rng.uniform(0, math.tau)
            d = rng.uniform(0, 0.15) * metre
            base = (d * math.cos(yaw), d * math.sin(yaw), 0.0)
            length = height * rng.uniform(0.6, 1.0)
            up = math.radians(rng.uniform(78, 88))
            # An even arc over the whole leaf (the round 9 shots: bent at
            # the tip, the leaves read as hooks).
            bend = math.radians(rng.uniform(6, 26))
            rect = straight[rng.randrange(len(straight))]
            if i % every == 0:
                frond(leaf_builder, rect, length, yaw, up, bend, rng.uniform(-0.8, 0.8), segments, rng, base, 0.7, 1.0, 0.85)
        stalk_builder = Builder()
        for (x, y), tall, (lx, ly) in heads:
            at = lambda t: (x + lx * t * t, y + ly * t * t, tall * t)
            stem_r = 0.0045 * metre
            head_r = 0.012 * metre
            # The stalk to the head, the head, then the thin spike.
            stalk = [at(t) for t in (0.0, 0.35, 0.68)]
            tube(stalk_builder, stalk, [stem_r * 1.2, stem_r, stem_r], sides, (0.0, 0.5), 0.5)
            if level < 2:
                head = [at(t) for t in (0.68, 0.70, 0.82, 0.84)]
                tube(stalk_builder, head, [stem_r, head_r, head_r, stem_r], sides, (0.5, 1.0), 2.0)
                tube(stalk_builder, [at(0.84), at(1.0)], [stem_r * 0.6, stem_r * 0.2], 3, (0.0, 0.5), 0.5)
        suffix = "" if level == 0 else f"_LOD{level}"
        leaves_object = leaf_builder.add_object(f"{name}{suffix}", leaf_mat)
        joined(leaves_object, stalk_builder.add_object(f"{name}Stalks{suffix}", stalk_mat))
        objects.append(leaves_object)
    return objects


def duckweed(name, maps, size, cards, seed):
    """A floating film of duckweed: a few overlapping flat cards of tiny
    fronds, a few millimetres up (on water, or on mud just after it)."""
    mat = material("Duckweed", maps, "duckweed", {})
    metre = UNITS_PER_METRE
    objects = []
    for level, keep in enumerate([cards, max(2, cards // 2), 1]):
        rng = random.Random(seed)
        builder = Builder()
        for i in range(cards):
            a = rng.uniform(0, math.tau)
            d = size * 0.3 * math.sqrt(rng.random()) if i else 0.0
            centre = (d * math.cos(a), d * math.sin(a))
            half = size * rng.uniform(0.3, 0.5)
            turn = rng.uniform(0, math.tau)
            lift = (0.003 + 0.001 * i) * metre
            if i >= keep:
                continue
            rows = []
            for r in range(3):
                row = []
                for c in range(3):
                    u, v = c / 2 * 2 - 1, r / 2 * 2 - 1
                    x = centre[0] + (u * math.cos(turn) - v * math.sin(turn)) * half
                    y = centre[1] + (u * math.sin(turn) + v * math.cos(turn)) * half
                    row.append((x, y, lift))
                rows.append(row)
            builder.grid(rows, lambda r, c: (c / 2, r / 2))
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


# How far the needle carpet should be drawn, once the ground under the
# taiga's trees no longer draws near-black (see needle_carpet).
NEEDLE_CARPET_DISTANCE = 70.0


def needle_carpet(name, maps, cards, radius, seed):
    """A carpet of fallen pine needles: overlapping cards of drawn needles
    (each 15 to 25 cm across), lying a few millimetres to two centimetres
    up, tipped a little, thickest in the middle and lower at the rim, so
    the ground under them reads as a deep, loose layer of needles (Paul's
    notes, 2026-12-24) rather than a flat texture."""
    # By its 1.6 m width it's drawn some 550 units out, and its overlapping
    # cut-out cards cost 3 ms in the taiga's wide view (the round 2 PC
    # shots, 2026-12-25). NEEDLE_CARPET_DISTANCE (its file's
    # `axcenity_draw_distance`) would end it 25 m out, but the bare
    # ground under the taiga's trees draws near-black for now, so past it
    # the floor would turn dark: kept out until that's fixed.
    mat = material("Needles", maps, "needles", {})
    metre = UNITS_PER_METRE
    objects = []
    for level, keep in enumerate([cards, cards // 2, cards // 5]):
        rng = random.Random(seed)
        builder = Builder()
        for i in range(cards):
            # Gathered to the middle and thinning out (a normal spread, cut
            # at the radius), so overlapping patches merge with no rim.
            a = rng.uniform(0, math.tau)
            d = min(radius, abs(rng.gauss(0.0, radius * 0.45)))
            centre = (d * math.cos(a), d * math.sin(a))
            # 22 to 32 cm cards, so their needles are 5 to 8 cm long, a
            # pine's (the round 7 shots: short ones read as grit).
            half = rng.uniform(0.11, 0.16) * metre
            turn = rng.uniform(0, math.tau)
            rim = d / radius
            lift = (0.002 + 0.014 * (1 - rim) * rng.random() + 0.0004 * i / cards) * metre
            tip = (rng.uniform(-0.12, 0.12), rng.uniform(-0.12, 0.12))
            if i >= keep:
                continue
            rows = []
            for r in range(2):
                row = []
                for c in range(2):
                    u, v = c * 2 - 1, r * 2 - 1
                    x = centre[0] + (u * math.cos(turn) - v * math.sin(turn)) * half
                    y = centre[1] + (u * math.sin(turn) + v * math.cos(turn)) * half
                    z = lift + (u * tip[0] + v * tip[1]) * half
                    row.append((x, y, max(z, 0.001 * metre)))
                rows.append(row)
            builder.grid(rows, lambda r, c: (c, r))
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def bark_chips(name, maps, count, radius, seed):
    """Flakes of pine bark lying where they fell: thick, curled plates 8 to
    26 cm long (slabs as big as the target's, 2026-12-24), the outer bark up (a few face down, showing the red-brown
    inner side), their broken edges the inner bark's colour, each pressed
    a little into the needles."""
    mat = material("BarkChip", maps, "barkchip", {}, cut_out=False)
    metre = UNITS_PER_METRE
    objects = []
    for level, (along, across) in enumerate([(6, 4), (3, 2), (1, 1)]):
        rng = random.Random(seed)
        builder = Builder()
        for _ in range(count):
            # Mostly flakes, two in five a slab (the target's bark lies in
            # slabs as long as a cone is four times; one in four were too
            # few in the round 9 shots).
            length = (rng.uniform(0.28, 0.42) if rng.random() < 0.4 else rng.uniform(0.08, 0.24)) * metre
            width = length * rng.uniform(0.35, 0.6)
            thick = rng.uniform(0.01, 0.022) * metre
            curl = rng.uniform(0.15, 0.45)
            a, d = rng.uniform(0, math.tau), radius * math.sqrt(rng.random())
            cx, cy = d * math.cos(a), d * math.sin(a)
            turn = rng.uniform(0, math.tau)
            flipped = rng.random() < 0.1
            u0 = rng.uniform(0, 0.25)
            v0 = rng.uniform(0, 0.6)
            # A broken outline: the width wanders along the plate and
            # narrows to its ends, unevenly on each side.
            sides = [[rng.uniform(0.55, 1.0) for _ in range(5)] for _ in range(2)]
            ends = (rng.uniform(0.3, 0.7), rng.uniform(0.3, 0.7))

            def spread(i, side):
                k = min(3.999, i * 4)
                n = int(k)
                f = sides[side][n] + (sides[side][n + 1] - sides[side][n]) * (k - n)
                taper = min(1.0, i / 0.25 * (1 - ends[0]) + ends[0], (1 - i) / 0.25 * (1 - ends[1]) + ends[1])
                return f * taper

            def point(i, j, lift):
                # i along, j across (both 0..1); curled across, so the
                # plate's middle stands higher than its long edges.
                x = (i - 0.5) * length
                y = (j - 0.5) * width * spread(i, 0 if j < 0.5 else 1)
                z = curl * width * (0.25 - (j - 0.5) ** 2) + lift - 0.003 * metre
                x, y = x * math.cos(turn) - y * math.sin(turn), x * math.sin(turn) + y * math.cos(turn)
                return (cx + x, cy + y, max(z, -0.004 * metre))

            def face(lift, u_left, outer_up):
                rows = [[point(i / along, j / across, lift) for i in range(along + 1)] for j in range(across + 1)]
                if not outer_up:
                    rows = rows[::-1]
                return rows

            top_u = 0.5 + 0.25 * u0 if flipped else u0
            bottom_u = u0 if flipped else 0.5 + 0.25 * u0
            span_u, span_v = 0.22, length / (0.6 * metre)
            builder.grid(
                face(thick, top_u, True),
                lambda r, c, u=top_u: (u + span_u * r / across, v0 + span_v * c / along),
            )
            builder.grid(
                face(0.0, bottom_u, False),
                lambda r, c, u=bottom_u: (u + span_u * (across - r) / across, v0 + span_v * c / along),
            )
            # The broken edges all round, in the inner bark's colour.
            ring = (
                [(i / along, 0.0) for i in range(along)]
                + [(1.0, j / across) for j in range(across)]
                + [(1 - i / along, 1.0) for i in range(along)]
                + [(0.0, 1 - j / across) for j in range(across + 1)]
            )
            builder.grid(
                [[point(i, j, 0.0) for i, j in ring], [point(i, j, thick) for i, j in ring]],
                lambda r, c, n=len(ring): (0.75 + 0.2 * c / n, 0.9 + 0.05 * r),
            )
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def pine_cones(name, maps, count, radius, seed):
    """Fallen pine cones, open and egg-shaped (the engine shots of
    2026-12-24 read as flat ovals beside Paul's target): a tapering core
    with thick, woody scales set round it in the cone's spiral (the golden
    angle), each a wedge standing well out from the core and widening to
    a blunt tip, the middle ones opened widest. Most lie on their sides,
    some propped up at one end, at every turn."""
    mat = material("PineCone", maps, "cone", {}, cut_out=False)
    metre = UNITS_PER_METRE
    layout = random.Random(seed)
    cones = []
    for _ in range(count):
        a = layout.uniform(0, math.tau)
        d = radius * math.sqrt(layout.random())
        cones.append(
            dict(
                at=(d * math.cos(a), d * math.sin(a)),
                yaw=layout.uniform(0, math.tau),
                # Propped on a needle or a twig at one end, now and then.
                pitch=math.radians(layout.choice([0, 0, 8, 15, 25])),
                length=layout.uniform(0.08, 0.12) * metre,
                scales=layout.choice([34, 38, 42]),
                spin=layout.uniform(0, math.tau),
                open=layout.uniform(0.75, 1.1),
            )
        )
    objects = []
    for level, (share, sides) in enumerate([(1.0, 8), (0.45, 6), (0.0, 5)]):
        builder = Builder()
        for cone in cones:
            length = cone["length"]
            girth = length * 0.29 * cone["open"]
            axis = (
                math.cos(cone["yaw"]) * math.cos(cone["pitch"]),
                math.sin(cone["yaw"]) * math.cos(cone["pitch"]),
                math.sin(cone["pitch"]),
            )
            across = (-math.sin(cone["yaw"]), math.cos(cone["yaw"]), 0.0)
            # The third axis, square to both.
            lift_axis = (
                axis[1] * across[2] - axis[2] * across[1],
                axis[2] * across[0] - axis[0] * across[2],
                axis[0] * across[1] - axis[1] * across[0],
            )
            # Resting on the ground: the middle as high as the cone is
            # thick, more where one end is propped up.
            height = girth * 0.95 + math.sin(cone["pitch"]) * length * 0.5

            def place(t, angle, out):
                # A point `t` along the cone (0 at its stalk), `angle` round
                # it, `out` from its axis.
                x = (t - 0.5) * length
                ca, sa = math.cos(angle), math.sin(angle)
                return (
                    cone["at"][0] + axis[0] * x + (across[0] * ca + lift_axis[0] * sa) * out,
                    cone["at"][1] + axis[1] * x + (across[1] * ca + lift_axis[1] * sa) * out,
                    height + axis[2] * x + (across[2] * ca + lift_axis[2] * sa) * out,
                )

            # Egg-shaped: widest a third of the way from the stalk.
            profile = lambda t: girth * max(0.2, math.sin(math.pi * min(1.0, t) ** 0.8) ** 0.6)
            steps = (0.0, 0.2, 0.4, 0.6, 0.8, 1.0)
            core = [place(t, 0, 0) for t in steps]
            if share == 0.0:
                # The farthest level: the cone's outline as a fat tube.
                tube(builder, core, [profile(t) * 0.95 for t in steps], sides, (0.3, 0.6), 1.0)
                continue
            tube(builder, core, [profile(t) * 0.5 for t in steps], sides, (0.0, 0.3), 1.0)
            count = int(cone["scales"] * share)
            for i in range(count):
                t = 0.04 + 0.92 * (i + 0.5) / count
                angle = cone["spin"] + i * 2.39996
                body = profile(t)
                # Standing out from the core, tipped toward the cone's tip,
                # the middle ones most open.
                root_r, tip_r = body * 0.45, body * (1.05 + 0.2 * math.sin(math.pi * t))
                rise = length * (0.05 + 0.04 * (1 - math.sin(math.pi * t)))
                w_root = math.tau * body * 0.45 / 8 * 0.9
                w_tip = math.tau * tip_r / 8 * 0.75
                thick = length * 0.035
                side = (
                    -math.sin(angle) * across[0] + math.cos(angle) * lift_axis[0],
                    -math.sin(angle) * across[1] + math.cos(angle) * lift_axis[1],
                    -math.sin(angle) * across[2] + math.cos(angle) * lift_axis[2],
                )
                root = place(t, angle, root_r)
                tip = place(t + rise / length, angle, tip_r)
                # Its back (toward the stalk) a scale's thickness under its
                # face.
                back = tuple(-a * thick for a in axis)

                def corner(p, w, sign, under=False):
                    q = tuple(p[j] + side[j] * w / 2 * sign for j in range(3))
                    return tuple(q[j] + back[j] for j in range(3)) if under else q

                top = [corner(root, w_root, -1), corner(root, w_root, 1), corner(tip, w_tip, 1), corner(tip, w_tip, -1)]
                under = [corner(root, w_root, -1, True), corner(root, w_root, 1, True), corner(tip, w_tip, 1, True), corner(tip, w_tip, -1, True)]
                u = 0.3 + 0.6 * ((i * 0.137) % 1.0)
                quads = [
                    (top, [(u, 0.0), (u + 0.08, 0.0), (u + 0.08, 0.12), (u, 0.12)]),
                    (under[::-1], [(u, 0.2), (u, 0.32), (u + 0.08, 0.32), (u + 0.08, 0.2)]),
                    # The blunt, weathered tip and the two sides.
                    ([top[3], top[2], under[2], under[3]], [(u, 0.5), (u + 0.08, 0.5), (u + 0.08, 0.53), (u, 0.53)]),
                    ([top[2], top[1], under[1], under[2]], [(u, 0.6), (u + 0.08, 0.6), (u + 0.08, 0.63), (u, 0.63)]),
                    ([top[0], top[3], under[3], under[0]], [(u, 0.7), (u + 0.08, 0.7), (u + 0.08, 0.73), (u, 0.73)]),
                ]
                # Further off, the sides are too thin to see.
                for corners, uvs in quads if level == 0 else quads[:3]:
                    base = len(builder.vertices)
                    builder.vertices.extend(corners)
                    builder.faces.append([base, base + 1, base + 2, base + 3])
                    builder.uvs.extend(uvs)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def bilberry_maps(out: Path):
    """A bilberry leaf, drawn: a small oval leaf with a blunt point, a
    paler midrib and faint side veins, darker toward its edge; the strip
    along the bottom is its stems' green (the round 10 shots: sprays cut
    from a tree's leaf cards read as lime cardboard)."""
    size, over = 256, 4
    big = size * over
    colour = Image.new("RGB", (big, big), (66, 88, 48))
    alpha = Image.new("L", (big, big), 0)
    paint, cut = ImageDraw.Draw(colour), ImageDraw.Draw(alpha)
    # The leaf fills the picture above the stem strip, its foot at the bottom.
    top, foot, half = 0.03 * big, 0.9 * big, 0.3 * big
    outline = []
    for i in range(41):
        f = i / 40
        y = foot + (top - foot) * f
        w = half * math.sin(math.pi * f) ** 0.8 * (1 - 0.25 * f)
        outline.append((big / 2 + w, y))
    outline += [(big - x, y) for x, y in reversed(outline)]
    # A mid green (a shaded bilberry leaf measures about 77, 105, 27; the
    # engine shots, 2026-12-25: 116, 166, 46 read as saturated lime).
    paint.polygon(outline, fill=(80, 108, 58))
    cut.polygon(outline, fill=255)
    for i in range(1, 7):
        f = i / 7
        y = foot + (top - foot) * f
        w = half * math.sin(math.pi * f) ** 0.8 * 0.8
        for sign in (-1, 1):
            paint.line([(big / 2, y), (big / 2 + sign * w, y - 0.08 * big)], fill=(72, 98, 52), width=over)
    paint.line([(big / 2, foot), (big / 2, top + 0.05 * big)], fill=(98, 120, 72), width=2 * over)
    paint.rectangle([0, 0.94 * big, big, big], fill=(82, 102, 56))
    cut.rectangle([0, 0.94 * big, big, big], fill=255)
    c = np.asarray(colour.resize((size, size), Image.LANCZOS), np.float32) / 255.0
    a = np.asarray(alpha.resize((size, size), Image.LANCZOS), np.float32) / 255.0
    # Darker toward the rim, as a leaf's edge curls under.
    rim = np.asarray(Image.fromarray((a * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(5)), np.float32) / 255.0
    c = c * (0.8 + 0.2 * rim[..., None])
    a = np.where(a > 0.5, 1.0, 0.0)
    save_png(out / "bilberryleaf_color.png", bleed(c, a, 6), a)
    flat = np.zeros((size, size, 3), np.float32)
    flat[..., :] = (0.5, 0.5, 1.0)
    save_jpg(out / "bilberryleaf_normal.jpg", flat)
    save_jpg(out / "bilberryleaf_orm.jpg", orm(np.ones((size, size), np.float32), np.full((size, size), 0.7, np.float32)))


def bilberry(name, maps, height, seed, extras):
    """A bilberry, the way it grows on a pine wood's floor: a knee-high
    tuft of green, angular, kinked stems rising from one spot and
    branching, small oval leaves alternating along them on short stalks,
    held out and up. Far copies keep fewer, larger leaves and fewer stems."""
    mat = material(f"{name}Leaves", maps, "bilberryleaf", extras)
    metre = UNITS_PER_METRE
    objects = []
    for level, (keep, sides, grow) in enumerate([(1.0, 4, 1.0), (0.45, 3, 1.4), (0.2, 3, 2.0)]):
        rng = random.Random(seed)
        builder = Builder()
        leaf_count = 0

        def stem(start, direction, length, radius, depth):
            nonlocal leaf_count
            points, here = [start], start
            d = direction
            segments = max(3, int(length / (0.03 * metre)))
            for i in range(segments):
                # Kinked: each joint turns a little, the way bilberry
                # stems zig-zag.
                d = add(d, (rng.uniform(-0.25, 0.25), rng.uniform(-0.25, 0.25), rng.uniform(-0.05, 0.12)))
                n = math.sqrt(sum(c * c for c in d))
                d = scale(d, 1 / n)
                here = add(here, scale(d, length / segments))
                points.append(here)
            radii = [radius * (1 - 0.6 * i / segments) for i in range(segments + 1)]
            if depth == 0 or level < 2:
                tube(builder, points, radii, sides, (0.1, 0.9), 0.04 / (length + 1e-6))
            # Side branches from the upper part.
            if depth == 0:
                for _ in range(rng.randint(4, 6) if level < 2 else 1):
                    i = rng.randint(segments // 3, segments - 1)
                    side = (rng.uniform(-1, 1), rng.uniform(-1, 1), 0.6)
                    n = math.sqrt(sum(c * c for c in side))
                    stem(points[i], scale(side, 1 / n), length * rng.uniform(0.3, 0.5), radius * 0.6, 1)
            # Leaves along the outer two thirds, alternating.
            run, along = 0.0, []
            for a, b in zip(points, points[1:]):
                run += math.dist(a, b)
                along.append((run, a, b))
            spacing = 0.008 * metre
            k, at = 0, run * (0.18 if depth == 0 else 0.1)
            while at < run:
                for dist, a, b in along:
                    if dist >= at:
                        break
                axis = tuple(b[j] - a[j] for j in range(3))
                n = math.sqrt(sum(c * c for c in axis)) or 1.0
                axis = scale(axis, 1 / n)
                k += 1
                leaf_count += 1
                if rng.random() < keep:
                    yaw = k * math.pi + rng.uniform(-0.5, 0.5)
                    out_dir = (math.cos(yaw), math.sin(yaw), 0.0)
                    # Square to the stem, then lifted.
                    dot = sum(out_dir[j] * axis[j] for j in range(3))
                    out_dir = add(out_dir, scale(axis, -dot))
                    n = math.sqrt(sum(c * c for c in out_dir)) or 1.0
                    out_dir = scale(out_dir, 1 / n)
                    rise = rng.uniform(0.1, 0.45)
                    forward = add(scale(out_dir, math.cos(rise)), scale(axis, math.sin(rise)))
                    across = (
                        forward[1] * axis[2] - forward[2] * axis[1],
                        forward[2] * axis[0] - forward[0] * axis[2],
                        forward[0] * axis[1] - forward[1] * axis[0],
                    )
                    n = math.sqrt(sum(c * c for c in across)) or 1.0
                    across = scale(across, 1 / n)
                    length = rng.uniform(0.028, 0.04) * metre * grow
                    width = length * 0.92
                    foot = add(b, scale(forward, 0.003 * metre))
                    rows = []
                    for r in range(3):
                        f = r / 2
                        droop = (0.0, 0.0, -0.18 * length * f * f)
                        centre = add(add(foot, scale(forward, f * length)), droop)
                        rows.append([
                            add(centre, scale(across, -width / 2)),
                            add(centre, (0.0, 0.0, width * 0.1)),
                            add(centre, scale(across, width / 2)),
                        ])
                    builder.grid(rows, lambda r, c: (c / 2, 0.06 + 0.94 * r / 2))
                at += spacing * rng.uniform(0.8, 1.2) / max(keep, 0.2) ** 0.0

        for i in range(rng.randint(10, 13)):
            yaw = rng.uniform(0, math.tau)
            lean = math.radians(rng.uniform(15, 45))
            direction = (math.sin(lean) * math.cos(yaw), math.sin(lean) * math.sin(yaw), math.cos(lean))
            foot = (rng.uniform(-0.03, 0.03) * metre, rng.uniform(-0.03, 0.03) * metre, -0.01 * metre)
            stem(foot, direction, height * rng.uniform(0.55, 1.0), 0.0022 * metre, 0)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def spruce_seedling(name, maps, cells, height, seed):
    """A young spruce: a thin leader with whorls of needle sprays, longest
    at the bottom, and one spray standing on top."""
    needles = material(
        "SpruceNeedles", maps, "spruce",
        {"axcenity_sway": 0.3, "axcenity_flutter": 0.04, "axcenity_translucency": 0.2, "axcenity_evergreen": 1.0},
    )
    bark = material("SpruceStem", maps, "twig", {"axcenity_sway": 0.3}, cut_out=False)
    metre = UNITS_PER_METRE
    objects = []
    for level, (whorls, per, sides) in enumerate([(7, 8, 5), (5, 5, 4), (3, 3, 3)]):
        rng = random.Random(seed)
        builder = Builder()
        for w in range(whorls):
            t = 0.15 + 0.75 * w / whorls
            z = height * t
            length = (0.5 - 0.36 * t) * height
            turn = rng.uniform(0, math.tau)
            for k in range(per):
                yaw = turn + k / per * math.tau + rng.uniform(-0.3, 0.3)
                frond(
                    builder, cells[rng.randrange(len(cells))], length, yaw,
                    math.radians(rng.uniform(10, 30)), math.radians(rng.uniform(5, 20)),
                    rng.uniform(-0.3, 0.3), 2, rng, (0.0, 0.0, z), 1.0,
                )
        frond(builder, cells[0], height * 0.22, 0.0, math.radians(88), 0.0, 0.0, 2, rng, (0.0, 0.0, height * 0.86), 1.0)
        stem = Builder()
        tube(stem, [(0, 0, 0), (0, 0, height * 0.5), (0, 0, height * 0.9)], [0.006 * metre, 0.004 * metre, 0.002 * metre], sides, (0.0, 0.3), 1.0)
        suffix = "" if level == 0 else f"_LOD{level}"
        sprays = builder.add_object(f"{name}{suffix}", needles)
        joined(sprays, stem.add_object(f"{name}Stem{suffix}", bark))
        objects.append(sprays)
    return objects


# The edge weeds' one atlas (2048 px square): where each picture is, in
# pixels (x0, y0, x1, y1, image top down), its foot at its cell's bottom.
WEED_CELLS = {
    # Tall leaf cells, 1000 px high: four dandelion leaves (the fourth
    # yellowing), three plantain leaves (the third yellowing), a plantain
    # seed spike and two meadow grass panicles; two sow thistle leaves.
    "dandelion0": (0, 0, 192, 1000),
    "dandelion1": (192, 0, 384, 1000),
    "dandelion2": (384, 0, 576, 1000),
    "dandelion3": (576, 0, 768, 1000),
    "plantain0": (768, 0, 1088, 1000),
    "plantain1": (1088, 0, 1408, 1000),
    "plantain2": (1408, 0, 1728, 1000),
    "spike": (1728, 0, 1856, 1000),
    "panicle0": (1856, 0, 2048, 1000),
    "panicle1": (0, 1000, 192, 2000),
    "sow0": (192, 1000, 512, 2000),
    "sow1": (512, 1000, 832, 2000),
    # Small cells, 250 px high.
    "blades0": (832, 1000, 1088, 1500),
    "blades1": (1088, 1000, 1344, 1500),
    "sow_stem": (1344, 1000, 1600, 1500),
    "clover": (1600, 1000, 1850, 1250),
    "clover_old": (1850, 1000, 2048, 1198),
    "clover_flower": (1600, 1250, 1850, 1500),
    "head_top": (832, 1500, 1082, 1750),
    "head_side": (1082, 1500, 1332, 1750),
    "puff": (1332, 1500, 1582, 1750),
    "bud": (1582, 1500, 1707, 1750),
    "sow_bud": (1707, 1500, 1832, 1750),
    "sow_top": (832, 1750, 1082, 2000),
    "sow_side": (1082, 1750, 1332, 2000),
    "sow_puff": (1332, 1750, 1582, 2000),
    # Joint grass: denser fans of olive blades, one fresher, one drier.
    "joint0": (1582, 1750, 1815, 2000),
    "joint1": (1815, 1750, 2048, 2000),
}
WEED_SIZE = 2048
# The stalks' green, a strip along the bottom: tubes take u across it and
# a little of v.
WEED_STALK_UV = (0.05, 0.95)
WEED_STALK_V = 0.012


def weed_rect(key):
    """A cell of [`WEED_CELLS`] as UVs (u0, u1, v0, v1), v0 its foot."""
    x0, y0, x1, y1 = WEED_CELLS[key]
    return (x0 / WEED_SIZE, x1 / WEED_SIZE, 1 - y1 / WEED_SIZE, 1 - y0 / WEED_SIZE)


def weed_maps(out: Path):
    """The edge weeds' pictures, drawn (no scans), with a drawn relief for
    their normal map: dandelion leaves deeply and unevenly toothed, their
    teeth hooked back toward the foot, a grooved midrib; broad plantain
    leaves with wavy edges and five to seven sunken ribs, the blade
    puckered between them, on a narrow channelled stalk; white clover's
    leaflet with its notch and pale chevron; a dandelion head of fine
    notched strap florets, its seed clock and bud; a clover head of
    separate florets, the lowest brown and turned down; a plantain spike;
    meadow grass blades and open panicles; a sow thistle's lobed, clasping,
    spiny-edged leaves, its pale yellow heads, urn-shaped buds and seed
    puffs; and the stalks' green."""
    over = 2
    big = WEED_SIZE * over
    colour = Image.new("RGB", (big, big), (84, 118, 46))
    alpha = Image.new("L", (big, big), 0)
    # Height: 128 is the leaf's plane; ribs and grooves lower, puckers higher.
    relief = Image.new("L", (big, big), 128)
    paint, cut, lift = ImageDraw.Draw(colour), ImageDraw.Draw(alpha), ImageDraw.Draw(relief)
    rng = random.Random(97)

    def box(key):
        x0, y0, x1, y1 = WEED_CELLS[key]
        return x0 * over, y0 * over, x1 * over, y1 * over

    def shape(points, fill):
        paint.polygon(points, fill=fill)
        cut.polygon(points, fill=255)

    def mixed(a, b, f):
        return tuple(int(a[i] + (b[i] - a[i]) * f) for i in range(3))

    # Dandelion leaves: narrow, a winged stalk, then many uneven teeth and
    # lobes pointing back toward the foot, deep sinuses between some, a
    # triangular end lobe; the fourth one yellowing.
    looks = [((62, 104, 32), (150, 170, 100)), ((56, 96, 30), (150, 92, 72)), ((70, 112, 38), (156, 174, 106)), ((126, 120, 58), (150, 136, 92))]
    for k, (green, rib) in enumerate(looks):
        x0, y0, x1, y1 = box(f"dandelion{k}")
        mid, foot, tip = (x0 + x1) / 2, y1 - 4 * over, y0 + 6 * over
        half = (x1 - x0) * 0.47
        at = lambda t: foot + (tip - foot) * t

        def envelope(t):
            # Widest past two thirds, narrowing to a winged stalk.
            if t <= 0.72:
                return half * (0.08 + 0.92 * math.sin(math.pi / 2 * t / 0.72) ** 1.3)
            return half * (1 - (t - 0.72) / 0.28 * 0.25)

        sides = []
        for side in (-1, 1):
            edge = [(mid, foot)]
            t = rng.uniform(0.1, 0.16)
            while t < 0.68:
                step = rng.uniform(0.08, 0.14)
                tb = min(0.7, t + step)
                # How deep the sinus runs toward the midrib: most nearly to
                # it, a few barely notched.
                inner = rng.uniform(0.1, 0.3) if rng.random() < 0.75 else rng.uniform(0.45, 0.65)
                edge.append((mid + side * envelope(t) * inner, at(t)))
                # The lobe's point, hooked back toward the foot, sharp.
                point_t = t - (tb - t) * rng.uniform(0.0, 0.45)
                edge.append((mid + side * envelope(t + 0.4 * (tb - t)) * rng.uniform(0.9, 1.05), at(max(0.02, point_t))))
                # Its upper edge back in to the next sinus, with a small
                # sharp tooth or two along it.
                for f in sorted(rng.uniform(0.3, 0.85) for _ in range(rng.randint(0, 2))):
                    edge.append((mid + side * envelope(t + f * (tb - t)) * (1 - f * 0.55), at(t + f * (tb - t) - 0.015)))
                    edge.append((mid + side * envelope(t + f * (tb - t)) * (0.92 - f * 0.55), at(t + f * (tb - t))))
                t = tb
            for i in range(13):
                f = i / 12
                tt = 0.7 + 0.3 * f
                w = envelope(tt) * (1 - f ** 1.4)
                # A few small sharp teeth up the end lobe.
                if i % 3 == 1 and i < 11:
                    w *= 1.12
                edge.append((mid + side * w, at(tt)))
            edge.append((mid, tip))
            sides.append(edge)
        shape(sides[0] + sides[1][::-1], green)
        # Yellowing from the tip on the old one; on all, a little paler
        # along the midrib.
        paint.line([(mid, foot), (mid, at(0.96))], fill=rib, width=4 * over)
        paint.line([(mid, foot), (mid, at(0.18))], fill=rib, width=8 * over)
        cut.line([(mid, foot), (mid, at(0.18))], fill=255, width=8 * over)
        # The midrib a groove; a few faint side veins.
        lift.line([(mid, foot), (mid, at(0.96))], fill=92, width=5 * over)
        for j in range(8):
            t = 0.2 + 0.7 * j / 8
            for side in (-1, 1):
                lift.line([(mid, at(t)), (mid + side * envelope(t) * 0.6, at(t + 0.04))], fill=112, width=2 * over)

    # Plantain leaves: a broad oval with a wavy edge on a narrow channelled
    # stalk a third of its length; five to seven ribs from the stalk to the
    # tip, sunken, the blade puckered between them; the third yellowing.
    for k, green in enumerate([(64, 110, 36), (76, 122, 42), (120, 116, 60)]):
        x0, y0, x1, y1 = box(f"plantain{k}")
        mid, foot, tip = (x0 + x1) / 2, y1 - 4 * over, y0 + 6 * over
        half = (x1 - x0) * 0.47
        at = lambda t: foot + (tip - foot) * t
        blade0 = rng.uniform(0.28, 0.36)
        waves = rng.randint(7, 10)
        phase = rng.uniform(0, math.tau)

        def width(t, side=1):
            if t < blade0:
                return half * 0.055 * (1 + 0.6 * t / blade0)
            g = (t - blade0) / (1 - blade0)
            oval = math.sqrt(max(0.0, 1 - ((g - 0.4) / 0.6) ** 2)) * min(1.0, g / 0.1)
            # A gently wavy, faintly toothed edge.
            wave = 1 + 0.045 * math.sin(waves * math.pi * g + phase * side) + 0.02 * math.sin(31 * g + side)
            return half * max(0.055, oval * wave)

        outline = [(mid - width(i / 80, -1), at(i / 80)) for i in range(81)] + [(mid + width(i / 80, 1), at(i / 80)) for i in range(80, -1, -1)]
        shape(outline, green)
        ribs = rng.choice([5, 7])
        vein = tuple(min(255, c + 40) for c in green)
        lines = []
        for v in range(ribs):
            x = (v - (ribs - 1) / 2) / ((ribs - 1) / 2)
            points = []
            for i in range(31):
                t = blade0 + (1 - blade0) * i / 30
                g = (t - blade0) / (1 - blade0)
                # The ribs bow out with the blade and meet at its tip.
                points.append((mid + x * width(t) * 0.82 * (1 - 0.15 * g), at(t)))
            lines.append((points, x == 0))
        # Puckers: low domes between the ribs, in rows up the blade.
        for v in range(ribs - 1):
            for i in range(14):
                t = blade0 + (1 - blade0) * (i + rng.uniform(0.2, 0.8)) / 14
                g = (t - blade0) / (1 - blade0)
                xa = (v - (ribs - 1) / 2) / ((ribs - 1) / 2)
                xb = (v + 1 - (ribs - 1) / 2) / ((ribs - 1) / 2)
                cx = mid + (xa + xb) / 2 * width(t) * 0.82
                r = abs(xb - xa) * width(t) * 0.48
                if r < 2 * over:
                    continue
                lift.ellipse([cx - r, at(t) - r * 0.9, cx + r, at(t) + r * 0.9], fill=int(150 + 24 * rng.random()))
        # The ribs over the puckers: pale and sunken.
        for points, middle in lines:
            paint.line(points, fill=vein, width=(4 if middle else 2) * over)
            lift.line(points, fill=78, width=(6 if middle else 4) * over)
        stalk_green = mixed(green, (150, 170, 110), 0.45)
        paint.line([(mid, foot), (mid, at(blade0 + 0.04))], fill=stalk_green, width=int(half * 0.11))
        lift.line([(mid, foot), (mid, at(blade0))], fill=104, width=int(half * 0.04))

    # A plantain's seed spike: a tight column of tiny brown-green capsules,
    # pale stamens toward its top.
    x0, y0, x1, y1 = box("spike")
    mid = (x0 + x1) / 2
    for i in range(1100):
        t = rng.random()
        y = y1 - 6 * over - (y1 - y0 - 12 * over) * t
        r = (x1 - x0) * 0.26 * (1 - 0.6 * t * t)
        x = mid + rng.uniform(-r, r)
        s = rng.uniform(2.5, 4.5) * over
        fill = (196, 186, 146) if t > 0.75 and rng.random() < 0.5 else (int(96 + 34 * rng.random()), int(100 + 26 * rng.random()), 56)
        shape([(x - s, y), (x, y - s * 1.4), (x + s, y), (x, y + s * 1.4)], fill)

    # Meadow grass seed heads: open, pyramid-shaped, branches in pairs
    # standing out from the stem, each with a few oval spikelets, pale
    # green, some flushed purple.
    for key in ("panicle0", "panicle1"):
        x0, y0, x1, y1 = box(key)
        mid, foot, tip = (x0 + x1) / 2, y1 - 2 * over, y0 + 6 * over
        paint.line([(mid, foot), (mid, tip)], fill=(120, 150, 74), width=6 * over)
        cut.line([(mid, foot), (mid, tip)], fill=255, width=6 * over)
        nodes = rng.randint(5, 7)
        for j in range(nodes):
            t = 0.08 + 0.85 * j / nodes
            y = foot + (tip - foot) * t
            for side in (-1, 1):
                reach = (x1 - x0) * 0.47 * (1 - 0.8 * t) * rng.uniform(0.7, 1.0)
                angle = math.radians(rng.uniform(40, 75))
                end = (mid + side * reach, y - reach / math.tan(angle))
                paint.line([(mid, y), end], fill=(120, 150, 74), width=4 * over)
                cut.line([(mid, y), end], fill=255, width=4 * over)
                for s in range(rng.randint(2, 5)):
                    f = 0.35 + 0.65 * s / 4
                    cx, cy = mid + (end[0] - mid) * f, y + (end[1] - y) * f
                    tint = (150, 132, 128) if rng.random() < 0.25 else (164, 186, 112)
                    r = 10 * over
                    shape([(cx, cy - r * 1.6), (cx + r * 0.6, cy), (cx, cy + r * 0.8), (cx - r * 0.6, cy)], tint)

    # White clover: a broad leaflet, a small notch at its tip, finely
    # toothed, the pale chevron across it; and one going brown.
    for key, green, mark in (("clover", (56, 100, 36), (150, 178, 126)), ("clover_old", (120, 116, 46), (160, 150, 98))):
        x0, y0, x1, y1 = box(key)
        cx, r = (x0 + x1) / 2, (x1 - x0) * 0.42
        cy = y0 + (y1 - y0) * 0.44
        points = []
        for i in range(73):
            a = math.pi / 2 + i / 72 * math.tau
            # Obovate: wider at the tip (top), a notch in the middle of it.
            sx, sy = math.cos(a), math.sin(a)
            w = r * (0.82 + 0.18 * -sy)
            off = (a - 3 * math.pi / 2 + math.pi) % math.tau - math.pi
            notch = 0.14 * r * math.exp(-off * off * 60)
            tooth = 1 + 0.015 * math.sin(60 * a)
            points.append((cx + sx * w * 0.9 * tooth, cy + sy * (r - notch) * tooth))
        shape(points, green)
        shape([(cx - 5 * over, y1 - 2 * over), (cx + 5 * over, y1 - 2 * over), (cx + 5 * over, cy + r * 0.7), (cx - 5 * over, cy + r * 0.7)], (90, 120, 56))
        for side in (-1, 1):
            paint.line([(cx, cy + r * 0.2), (cx + side * r * 0.5, cy - r * 0.15)], fill=mark, width=int(r * 0.08))
        paint.line([(cx, cy + r * 0.95), (cx, cy - r * 0.85)], fill=(84, 126, 56), width=2 * over)
        lift.line([(cx, cy + r * 0.95), (cx, cy - r * 0.85)], fill=100, width=3 * over)

    # A dandelion head from above: many fine strap florets, each notched at
    # its tip, strong yellow, deeper toward the middle, the inner ones
    # shorter; the head is built of three of these stacked as a dome.
    x0, y0, x1, y1 = box("head_top")
    cx, cy, r = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) * 0.47
    for ring, (count, inner, outer) in enumerate([(150, 0.55, 1.0), (130, 0.3, 0.75), (90, 0.05, 0.45)]):
        for i in range(count):
            a = rng.uniform(0, math.tau)
            reach = r * rng.uniform(inner + 0.1, outer)
            w = r * rng.uniform(0.028, 0.04)
            depth = ring / 2
            fill = (255, int(212 - 38 * depth + 10 * rng.random()), int(8 + 14 * rng.random()))
            ca, sa = math.cos(a), math.sin(a)
            base = (cx + ca * reach * 0.15, cy + sa * reach * 0.15)
            end = (cx + ca * reach, cy + sa * reach)
            nx, ny = -sa * w, ca * w
            # A strap with a notched end.
            shape([(base[0] - nx * 0.5, base[1] - ny * 0.5), (end[0] - nx, end[1] - ny), (end[0] - ca * w * 0.6, end[1] - sa * w * 0.6), (end[0] + nx, end[1] + ny), (base[0] + nx * 0.5, base[1] + ny * 0.5)], fill)
    paint.ellipse([cx - r * 0.08, cy - r * 0.08, cx + r * 0.08, cy + r * 0.08], fill=(232, 150, 10))
    # From the side: a dome of florets over green bracts, the outer bracts
    # turned down.
    x0, y0, x1, y1 = box("head_side")
    cx, base, r = (x0 + x1) / 2, y1 - (y1 - y0) * 0.4, (x1 - x0) * 0.46
    for i in range(320):
        a = math.radians(rng.uniform(4, 176))
        reach = r * rng.uniform(0.55, 1.0)
        w = rng.uniform(0.025, 0.045)
        shape([(cx, base), (cx + math.cos(a - w) * reach, base - math.sin(a - w) * reach * 0.7), (cx + math.cos(a + w) * reach, base - math.sin(a + w) * reach * 0.7)], (255, int(196 + 24 * rng.random()), 12))
    for i in range(11):
        a = math.radians(-70 + 140 * i / 10)
        tipx, tipy = cx + math.sin(a) * r * 0.55, base + abs(math.cos(a)) * r * 0.5
        shape([(cx - r * 0.1 + math.sin(a) * r * 0.1, base), (cx + r * 0.1 + math.sin(a) * r * 0.1, base), (tipx, tipy)], (86, 118, 46))
    shape([(cx - r * 0.06, base), (cx + r * 0.06, base), (cx + r * 0.05, y1 - 2 * over), (cx - r * 0.05, y1 - 2 * over)], (128, 150, 80))

    def puff(key, rays, middle):
        x0, y0, x1, y1 = box(key)
        cx, cy, r = (x0 + x1) / 2, (y0 + y1) / 2 - 8 * over, (x1 - x0) * 0.44
        for i in range(rays):
            a = rng.uniform(0, math.tau)
            reach = r * rng.uniform(0.75, 1.0)
            end = (cx + math.cos(a) * reach, cy + math.sin(a) * reach)
            paint.line([(cx, cy), end], fill=(236, 236, 228), width=over)
            cut.line([(cx, cy), end], fill=255, width=over)
            paint.ellipse([end[0] - 3 * over, end[1] - 3 * over, end[0] + 3 * over, end[1] + 3 * over], fill=(244, 244, 238))
            cut.ellipse([end[0] - 3 * over, end[1] - 3 * over, end[0] + 3 * over, end[1] + 3 * over], fill=255)
        paint.ellipse([cx - r * middle, cy - r * middle, cx + r * middle, cy + r * middle], fill=(120, 96, 60))
        cut.ellipse([cx - r * middle, cy - r * middle, cx + r * middle, cy + r * middle], fill=255)
        shape([(cx - 4 * over, cy), (cx + 4 * over, cy), (cx + 4 * over, y1 - 2 * over), (cx - 4 * over, y1 - 2 * over)], (128, 150, 80))

    puff("puff", 460, 0.12)
    puff("sow_puff", 380, 0.2)

    def bud(key, colour_top, urn):
        x0, y0, x1, y1 = box(key)
        cx = (x0 + x1) / 2
        w, top, bottom = (x1 - x0) * 0.3, y0 + (y1 - y0) * 0.2, y1 - (y1 - y0) * 0.25
        if urn:
            # Swollen at its foot, narrowing to a neck: a sow thistle bud.
            shape([(cx - w * 0.3, top), (cx + w * 0.3, top), (cx + w * 0.5, top + (bottom - top) * 0.4), (cx + w, bottom - (bottom - top) * 0.15), (cx + w * 0.6, bottom), (cx - w * 0.6, bottom), (cx - w, bottom - (bottom - top) * 0.15), (cx - w * 0.5, top + (bottom - top) * 0.4)], (96, 130, 60))
        else:
            shape([(cx, top - 8 * over), (cx + w, top + (bottom - top) * 0.4), (cx + w * 0.7, bottom), (cx - w * 0.7, bottom), (cx - w, top + (bottom - top) * 0.4)], (88, 124, 48))
        paint.line([(cx, top - 6 * over), (cx, top + 8 * over)], fill=colour_top, width=5 * over)
        shape([(cx - 4 * over, bottom), (cx + 4 * over, bottom), (cx + 4 * over, y1 - 2 * over), (cx - 4 * over, y1 - 2 * over)], (128, 150, 80))

    bud("bud", (230, 196, 30), False)
    bud("sow_bud", (200, 190, 80), True)

    # A clover head: a ball of many separate florets, each a small white
    # tube with a pointed, flared mouth, pointing out from the ball's
    # middle, a faint shadow line round each; the lowest browning and
    # turned down round the stalk.
    x0, y0, x1, y1 = box("clover_flower")
    cx, cy, r = (x0 + x1) / 2, (y0 + y1) / 2 - 14 * over, (x1 - x0) * 0.36
    florets = []
    for i in range(200):
        d, a = math.sqrt(rng.random()), rng.uniform(0, math.tau)
        florets.append((d, a))
    # The low and the far ones first, so the near white florets lie over
    # them.
    for d, a in sorted(florets, key=lambda f: (math.sin(f[1]) > 0.4, f[0]), reverse=True):
        x, y = cx + math.cos(a) * r * d, cy + math.sin(a) * r * d
        dx, dy = math.cos(a), math.sin(a)
        low = math.sin(a) > 0.4 and d > 0.55
        if low:
            # Turned down: hanging below the ball, browning.
            dx, dy = dx * 0.5, 1.0
            n = math.hypot(dx, dy)
            dx, dy = dx / n, dy / n
            fill = (int(150 + 34 * rng.random()), int(118 + 26 * rng.random()), 84)
        else:
            w = rng.random()
            fill = (int(236 + 16 * w), int(240 + 12 * w), int(224 + 18 * w))
        # Seen end on in the middle, side on round the rim.
        length = r * (0.12 + 0.3 * d) * rng.uniform(0.85, 1.15)
        width = r * rng.uniform(0.08, 0.1)
        if low:
            length *= 1.4
        tip = (x + dx * length * 0.6, y + dy * length * 0.6)
        base = (x - dx * length * 0.4, y - dy * length * 0.4)
        nx, ny = -dy, dx
        outline = [(base[0] - nx * width * 0.4, base[1] - ny * width * 0.4), (tip[0] - nx * width, tip[1] - ny * width), (tip[0] + dx * width * 0.7, tip[1] + dy * width * 0.7), (tip[0] + nx * width, tip[1] + ny * width), (base[0] + nx * width * 0.4, base[1] + ny * width * 0.4)]
        paint.polygon(outline, fill=fill, outline=(150, 152, 128))
        cut.polygon(outline, fill=255)
        paint.line([base, (base[0] + dx * length * 0.3, base[1] + dy * length * 0.3)], fill=(176, 186, 128), width=max(1, int(width * 0.6)))
        lift.ellipse([x - width, y - width, x + width, y + width], fill=150)
    shape([(cx - 4 * over, cy + r * 0.6), (cx + 4 * over, cy + r * 0.6), (cx + 4 * over, y1 - 2 * over), (cx - 4 * over, y1 - 2 * over)], (128, 150, 80))

    # Meadow grass: a fan of short, soft, bright blades from one foot.
    for k in range(2):
        x0, y0, x1, y1 = box(f"blades{k}")
        foot = ((x0 + x1) / 2, y1 - 2 * over)
        for j in range(7):
            lean = math.radians(-34 + 68 * (j + rng.uniform(0.2, 0.8)) / 7)
            length = (y1 - y0) * rng.uniform(0.6, 0.95)
            bend = rng.uniform(-0.25, 0.25)
            w = (x1 - x0) * 0.035
            left, right = [], []
            for i in range(13):
                f = i / 12
                a = lean + bend * f * f
                x = foot[0] + math.sin(a) * length * f
                y = foot[1] - math.cos(a) * length * f
                half_w = w * (1 - f) ** 0.7
                left.append((x - math.cos(a) * half_w, y - math.sin(a) * half_w))
                right.append((x + math.cos(a) * half_w, y + math.sin(a) * half_w))
            g = rng.uniform(0, 1)
            shape(left + right[::-1], (int(88 + 22 * g), int(140 + 24 * g), int(44 + 16 * g)))

    # Sow thistle leaves: soft, a little bluish green, cut into a few
    # backward-pointing lobes with a big triangular end lobe, every edge
    # finely spiny-toothed; clasping the stem with two pointed ears at
    # their foot (the stem leaf).
    def sow_leaf(key, green, lobes, ears):
        x0, y0, x1, y1 = box(key)
        mid, foot, tip = (x0 + x1) / 2, y1 - 4 * over, y0 + 6 * over
        half = (x1 - x0) * 0.47
        at = lambda t: foot + (tip - foot) * t
        sides = []
        for side in (-1, 1):
            edge = []
            if ears:
                edge += [(mid, foot - 10 * over), (mid + side * half * 0.9, foot + 2 * over), (mid + side * half * 0.5, at(0.1))]
            else:
                edge += [(mid, foot), (mid + side * half * 0.08, at(0.1))]
            marks = sorted(0.12 + 0.5 * (i + rng.uniform(-0.2, 0.2)) / max(1, lobes) for i in range(lobes)) + [0.62]
            for ta, tb in zip(marks, marks[1:]):
                # Each side its own: a deep sinus, then a lobe hooked back
                # toward the foot, narrower or broader.
                edge.append((mid + side * half * rng.uniform(0.1, 0.28), at(ta)))
                edge.append((mid + side * half * rng.uniform(0.5, 0.92), at(ta - rng.uniform(0.0, 0.05))))
                edge.append((mid + side * half * rng.uniform(0.35, 0.55), at(ta + 0.6 * (tb - ta))))
            # The end lobe, broad then to a point.
            for i in range(12):
                f = i / 11
                w = half * (0.95 * math.sin(math.pi * min(1.0, 0.25 + f * 0.75)) ** 0.8) * (1 - f) ** 0.6
                edge.append((mid + side * max(w, 0.0), at(0.62 + 0.37 * f)))
            edge.append((mid, tip))
            # Fine spiny teeth all round, standing out from the edge.
            toothed = []
            for (ax, ay), (bx, by) in zip(edge, edge[1:]):
                toothed.append((ax, ay))
                run = math.hypot(bx - ax, by - ay)
                n = max(1, int(run / (8 * over)))
                # Outward: across the edge, away from the midrib.
                ox, oy = (by - ay) / (run or 1.0), -(bx - ax) / (run or 1.0)
                if (ox * side) < 0:
                    ox, oy = -ox, -oy
                for k in range(1, n):
                    f = k / n
                    px, py = ax + (bx - ax) * f, ay + (by - ay) * f
                    toothed.append((px + ox * 3.5 * over, py + oy * 3.5 * over))
                    toothed.append((px + (bx - ax) / n * 0.4, py + (by - ay) / n * 0.4))
            toothed.append(edge[-1])
            sides.append(toothed)
        shape(sides[0] + sides[1][::-1], green)
        paint.line([(mid, foot), (mid, at(0.97))], fill=mixed(green, (200, 214, 180), 0.5), width=4 * over)
        lift.line([(mid, foot), (mid, at(0.97))], fill=96, width=5 * over)

    sow_leaf("sow0", (78, 116, 62), 3, False)
    sow_leaf("sow1", (86, 124, 66), 2, False)
    sow_leaf("sow_stem", (82, 120, 64), 2, True)
    # Its heads: paler and smaller than a dandelion's, fewer florets.
    x0, y0, x1, y1 = box("sow_top")
    cx, cy, r = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) * 0.46
    for i in range(170):
        a = rng.uniform(0, math.tau)
        reach = r * rng.uniform(0.35, 1.0)
        w = r * rng.uniform(0.035, 0.05)
        ca, sa = math.cos(a), math.sin(a)
        end = (cx + ca * reach, cy + sa * reach)
        shape([(cx - sa * w * 0.4, cy + ca * w * 0.4), (end[0] - sa * w, end[1] + ca * w), (end[0] + sa * w, end[1] - ca * w), (cx + sa * w * 0.4, cy - ca * w * 0.4)], (250, int(214 + 20 * rng.random()), 60))
    x0, y0, x1, y1 = box("sow_side")
    cx, base, r = (x0 + x1) / 2, y1 - (y1 - y0) * 0.45, (x1 - x0) * 0.4
    for i in range(140):
        a = math.radians(rng.uniform(10, 170))
        reach = r * rng.uniform(0.5, 1.0)
        w = rng.uniform(0.03, 0.06)
        shape([(cx, base), (cx + math.cos(a - w) * reach, base - math.sin(a - w) * reach * 0.55), (cx + math.cos(a + w) * reach, base - math.sin(a + w) * reach * 0.55)], (250, 222, 70))
    # The swollen green involucre under the florets.
    shape([(cx - r * 0.25, base), (cx + r * 0.25, base), (cx + r * 0.38, base + r * 0.45), (cx + r * 0.12, base + r * 0.75), (cx - r * 0.12, base + r * 0.75), (cx - r * 0.38, base + r * 0.45)], (96, 130, 60))
    shape([(cx - 4 * over, base + r * 0.7), (cx + 4 * over, base + r * 0.7), (cx + 4 * over, y1 - 2 * over), (cx - 4 * over, y1 - 2 * over)], (128, 150, 80))
    # The stalks' green strip.
    paint.rectangle([0, int(big * (1 - WEED_STALK_V * 1.6)), big, big], fill=(124, 148, 76))
    cut.rectangle([0, int(big * (1 - WEED_STALK_V * 1.6)), big, big], fill=255)
    # Joint grass: nine olive blades a fan, duller and browner than the
    # meadow grass's (the photos of weedy joints), each blade its own tone
    # so a run isn't one flat green; the second fan drier. Its own random
    # stream, after the rest, so the other cells are drawn as before.
    joint_rng = random.Random(131)
    for k, (fresh, dry) in enumerate([((74, 110, 42), (100, 118, 52)), ((84, 112, 44), (112, 122, 58))]):
        x0, y0, x1, y1 = box(f"joint{k}")
        foot = ((x0 + x1) / 2, y1 - 2 * over)
        for j in range(9):
            lean = math.radians(-30 + 60 * (j + joint_rng.uniform(0.2, 0.8)) / 9)
            length = (y1 - y0) * joint_rng.uniform(0.6, 0.96)
            bend = joint_rng.uniform(-0.3, 0.3)
            w = (x1 - x0) * 0.032
            left, right = [], []
            for i in range(13):
                f = i / 12
                ang = lean + bend * f * f
                x = foot[0] + math.sin(ang) * length * f
                y = foot[1] - math.cos(ang) * length * f
                half_w = w * (1 - f) ** 0.7
                # Kept inside its cell, off the neighbours'.
                inside = lambda px: min(max(px, x0 + over), x1 - over)
                left.append((inside(x - math.cos(ang) * half_w), y - math.sin(ang) * half_w))
                right.append((inside(x + math.cos(ang) * half_w), y + math.sin(ang) * half_w))
            shape(left + right[::-1], mixed(fresh, dry, joint_rng.uniform(0, 1) ** 1.5))

    c = np.asarray(colour.resize((WEED_SIZE, WEED_SIZE), Image.LANCZOS), np.float32) / 255.0
    a = np.asarray(alpha.resize((WEED_SIZE, WEED_SIZE), Image.LANCZOS), np.float32) / 255.0
    # A little darker toward each shape's rim, so the leaves read as
    # leaves and not flat paper.
    rim = np.asarray(Image.fromarray((a * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(5)), np.float32) / 255.0
    c = c * (0.86 + 0.14 * rim[..., None])
    # The relief: the drawn ribs and puckers, softened, plus a low dome
    # across each shape (from the blurred cut-out), as a normal map.
    height = np.asarray(relief.resize((WEED_SIZE, WEED_SIZE), Image.LANCZOS).filter(ImageFilter.GaussianBlur(2)), np.float32) / 255.0 - 0.5
    dome = np.asarray(Image.fromarray((a * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(6)), np.float32) / 255.0
    # The ribs and puckers shade the colour a little too, so they read
    # from afar where the normal map's detail is lost to mips.
    # The greens a little less vivid and less blue than drawn (the engine
    # shots: emerald, too vivid in shade by a grey wall): toward grey and
    # toward olive, the yellow and white flowers left alone.
    green = (c[..., 1] > c[..., 0]) & (c[..., 1] > c[..., 2] * 1.2)
    grey = c.mean(axis=-1, keepdims=True)
    toned = (c * 0.84 + grey * 0.16) * np.array([1.06, 0.98, 0.9], np.float32)
    c = np.where(green[..., None], np.clip(toned, 0.0, 1.0), c)
    soft = np.asarray(relief.resize((WEED_SIZE, WEED_SIZE), Image.LANCZOS).filter(ImageFilter.GaussianBlur(5)), np.float32) / 255.0 - 0.5
    c = np.clip(c * (1.0 + 0.5 * soft[..., None]), 0.0, 1.0)
    height = height * 0.7 + dome * 0.25
    dy, dx = np.gradient(height)
    strength = 8.0
    n = np.stack([-dx * strength, dy * strength, np.ones_like(dx)], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    a = np.where(a > 0.5, 1.0, 0.0)
    save_png(out / "weeds_color.png", bleed(c, a, 8), a)
    save_jpg(out / "weeds_normal.jpg", n * 0.5 + 0.5)
    # Matte, a little glossier on the plantain's waxy blade.
    rough = np.full((WEED_SIZE, WEED_SIZE), 0.74, np.float32)
    for key in ("plantain0", "plantain1"):
        x0, y0, x1, y1 = WEED_CELLS[key]
        rough[y0:y1, x0:x1] = 0.62
    save_jpg(out / "weeds_orm.jpg", orm(np.clip(0.85 + height * 0.6, 0.5, 1.0), rough))


WEED_KEYS = {"axcenity_sway": 0.5, "axcenity_flutter": 0.06, "axcenity_translucency": 0.4}


def weed_card(builder, foot, up, across, height, width, rect):
    """A flat card standing from `foot` along `up`, `width` across."""
    u0, u1, v0, v1 = rect
    half = scale(across, width / 2)
    top = add(foot, scale(up, height))
    rows = [[add(foot, scale(half, -1)), add(foot, half)], [add(top, scale(half, -1)), add(top, half)]]
    builder.grid(rows, lambda r, c: (u0 + (u1 - u0) * c, v0 + (v1 - v0) * r))


def crossed(builder, foot, up, height, width, rect, turn, cards=2):
    """`cards` cards crossed round the axis `up` from `foot`."""
    helper = (1.0, 0.0, 0.0) if abs(up[0]) < 0.9 else (0.0, 1.0, 0.0)
    side = (up[1] * helper[2] - up[2] * helper[1], up[2] * helper[0] - up[0] * helper[2], up[0] * helper[1] - up[1] * helper[0])
    side = scale(side, 1 / math.sqrt(sum(c * c for c in side)))
    other = (up[1] * side[2] - up[2] * side[1], up[2] * side[0] - up[0] * side[2], up[0] * side[1] - up[1] * side[0])
    for k in range(cards):
        a = turn + k / cards * math.pi
        across = add(scale(side, math.cos(a)), scale(other, math.sin(a)))
        weed_card(builder, foot, up, across, height, width, rect)


def flat_card(builder, centre, size, rect, turn, lift=(0.0, 0.0, 1.0)):
    """A square card lying face up round `centre` (a flower seen from above)."""
    u0, u1, v0, v1 = rect
    a = (math.cos(turn) * size / 2, math.sin(turn) * size / 2, 0.0)
    b = (-math.sin(turn) * size / 2, math.cos(turn) * size / 2, 0.0)
    rows = [[add(add(centre, scale(a, -1)), scale(b, -1)), add(add(centre, a), scale(b, -1))], [add(add(centre, scale(a, -1)), b), add(add(centre, a), b)]]
    builder.grid(rows, lambda r, c: (u0 + (u1 - u0) * c, v0 + (v1 - v0) * r))


def dome(builder, centre, up, radius, height, rect, turn, rings, sectors):
    """A low dome round `up` from `centre`, `radius` across and `height`
    high, `rect` laid over it from above (its middle at the top), so a round
    flower picture reads round from every side."""
    u0, u1, v0, v1 = rect
    helper = (1.0, 0.0, 0.0) if abs(up[0]) < 0.9 else (0.0, 1.0, 0.0)
    side = (up[1] * helper[2] - up[2] * helper[1], up[2] * helper[0] - up[0] * helper[2], up[0] * helper[1] - up[1] * helper[0])
    side = scale(side, 1 / math.sqrt(sum(c * c for c in side)))
    other = (up[1] * side[2] - up[2] * side[1], up[2] * side[0] - up[0] * side[2], up[0] * side[1] - up[1] * side[0])
    rows = []
    uvs = []
    for r in range(rings + 1):
        # From the rim (r = 0) to the top: the picture's edge at the rim.
        f = 1.0 - r / rings
        lift = height * math.sqrt(max(0.0, 1.0 - f * f))
        row, uv_row = [], []
        for k in range(sectors + 1):
            a = turn + k / sectors * math.tau
            x, y = math.cos(a) * f, math.sin(a) * f
            row.append(add(add(centre, scale(up, lift)), add(scale(side, x * radius), scale(other, y * radius))))
            uv_row.append((u0 + (u1 - u0) * (0.5 + 0.5 * x), v0 + (v1 - v0) * (0.5 + 0.5 * y)))
        rows.append(row)
        uvs.append(uv_row)
    # Turned to face out, as the leaf cards do.
    builder.grid(rows, lambda r, c: uvs[r][c], flip=True)


def stalk(builder, foot, height, lean, yaw, radius, rng, rings=5, sides=3):
    """A thin flower stalk bowing out as it rises; returns its points."""
    points = []
    for i in range(rings):
        t = i / (rings - 1)
        reach = math.sin(lean) * height * t * t
        points.append(add(foot, (reach * math.cos(yaw), reach * math.sin(yaw), math.cos(lean) * height * t)))
    tube(builder, points, [radius * (1 - 0.3 * i / (rings - 1)) for i in range(rings)], sides, WEED_STALK_UV, WEED_STALK_V / max(height, 1e-6))
    return points


def direction_of(points):
    a, b = points[-2], points[-1]
    d = tuple(b[i] - a[i] for i in range(3))
    n = math.sqrt(sum(c * c for c in d)) or 1.0
    return tuple(c / n for c in d)


def leaf(builder, rect, length, yaw, rise, droop, roll, segments, rng, base=(0, 0, 0), widen=1.2, curve=1.3, wave=0.0, waves=3, cup=0.25, columns=7):
    """A weed's leaf: a card `length` long leaving `base` at `rise` above
    level and bending down by `droop` by its tip, rolled by `roll`, cupped
    across by `cup` (its midrib low, its edges raised: a leaf, not a fern's
    arch), its edges rippling up and down by `wave` of its half width,
    `waves` times along it, the two edges out of step."""
    u0, u1, v0, v1 = rect
    aspect = (u1 - u0) / (v1 - v0)
    width = length * aspect * widen
    forward = (math.cos(yaw), math.sin(yaw), 0.0)
    side = (-math.sin(yaw), math.cos(yaw), 0.0)
    point = base
    rows = []
    step = length / segments
    phase = rng.uniform(0, math.tau)
    for i in range(segments + 1):
        t = i / segments
        angle = rise - droop * t**curve
        direction = add(scale(forward, math.cos(angle)), (0.0, 0.0, math.sin(angle)))
        tilt = roll * (0.3 + 0.7 * t)
        across = add(scale(side, math.cos(tilt)), (0.0, 0.0, math.sin(tilt)))
        up = (
            direction[1] * across[2] - direction[2] * across[1],
            direction[2] * across[0] - direction[0] * across[2],
            direction[0] * across[1] - direction[1] * across[0],
        )
        half = width / 2
        row = []
        for c in range(columns):
            x = -1.0 + 2.0 * c / (columns - 1)
            ripple = wave * half * math.sin(waves * math.pi * t + phase + (0.0 if x < 0 else 2.1)) * abs(x) ** 1.5
            lift_up = cup * half * x * x + ripple
            row.append(add(add(point, scale(across, half * x)), scale(up, lift_up)))
        rows.append(row)
        point = add(point, scale(direction, step))

    def uv_of(r, c):
        return (u0 + (u1 - u0) * c / (columns - 1), v0 + (v1 - v0) * r / segments)

    builder.grid(rows, uv_of)


def dandelion(name, maps, seed, heads, clocks, buds):
    """A dandelion as it grows at a wall's foot or in a pavement crack: a
    rosette of 26 to 34 narrow, deeply and unevenly toothed leaves (8 to
    24 cm) pressed close to the ground, curling a little at their edges,
    the inner ones shorter and more upright, the outermost few yellowing;
    and on hollow stalks above it domed yellow heads, a seed clock and a
    closed bud. Far copies keep fewer, wider leaves and no stalk tubes."""
    mat = material("DandelionLeaves", maps, "weeds", WEED_KEYS)
    metre = UNITS_PER_METRE
    objects = []
    for level, (keep, segments, columns) in enumerate([(1.0, 7, 7), (0.55, 4, 5), (0.32, 2, 3)]):
        rng = random.Random(seed)
        builder = Builder()
        count = rng.randint(26, 34)
        for i in range(count):
            yaw = i * 2.39996 + rng.uniform(-0.25, 0.25)
            inner = i / count
            outer = inner < 0.2
            length = rng.uniform(0.1, 0.24) * metre * (1.0 - 0.5 * inner)
            # Pressed close to the ground, the inner ones a little raised,
            # their tips curling back down to it.
            rise = math.radians(rng.uniform(1, 7) + 18 * inner**2)
            droop = rise * rng.uniform(0.8, 1.5) + math.radians(rng.uniform(0, 6))
            look = "dandelion3" if outer and rng.random() < 0.4 else f"dandelion{rng.randrange(3)}"
            roll = rng.uniform(-0.45, 0.45)
            if rng.random() <= keep:
                leaf(builder, weed_rect(look), length, yaw, rise, droop, roll, segments, rng, base=(0, 0, -0.003 * metre), widen=1.1 / max(keep, 0.5) ** 0.4, curve=1.2, wave=0.18, waves=rng.uniform(2.5, 4.5), cup=0.18, columns=columns)
        for kind, n in (("head", heads), ("puff", clocks), ("bud", buds)):
            for _ in range(n):
                yaw = rng.uniform(0, math.tau)
                tall = rng.uniform(0.1, 0.2) * metre * (1.35 if kind == "puff" else 0.6 if kind == "bud" else 1.0)
                lean = math.radians(rng.uniform(5, 22))
                foot = (rng.uniform(-0.01, 0.01) * metre, rng.uniform(-0.01, 0.01) * metre, 0.0)
                if level < 2:
                    points = stalk(builder, foot, tall, lean, yaw, 0.0024 * metre, rng)
                    top, up = points[-1], direction_of(points)
                else:
                    top = add(foot, (math.sin(lean) * tall * math.cos(yaw), math.sin(lean) * tall * math.sin(yaw), math.cos(lean) * tall))
                    up = (0.0, 0.0, 1.0)
                turn = rng.uniform(0, math.pi)
                if kind == "head":
                    size = rng.uniform(0.038, 0.05) * metre
                    # A real dome of florets (the engine shots: stacked flat
                    # cards read as discs and, edge on, as lines), the top
                    # picture laid over it from above so its ragged rim of
                    # strap florets cuts the edge, over the bracts seen
                    # from the side.
                    dome(builder, top, up, size / 2, size * 0.32, weed_rect("head_top"), turn, 3 if level < 2 else 2, 10 if level < 2 else 6)
                    crossed(builder, add(top, scale(up, -size * 0.35)), up, size * 0.7, size, weed_rect("head_side"), turn, 3 if level < 2 else 2)
                elif kind == "puff":
                    size = rng.uniform(0.04, 0.05) * metre
                    crossed(builder, add(top, scale(up, -size * 0.45)), up, size, size, weed_rect("puff"), turn, 4 if level < 2 else 2)
                    flat_card(builder, add(top, scale(up, size * 0.05)), size * 0.95, weed_rect("puff"), turn)
                else:
                    size = rng.uniform(0.018, 0.024) * metre
                    crossed(builder, add(top, scale(up, -size * 0.2)), up, size, size * 0.5, weed_rect("bud"), turn)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def plantain(name, maps, seed, spikes):
    """Broadleaf plantain, the weed of trodden paths and kerbs: nine to
    thirteen broad oval leaves with wavy edges, sunken ribs and a puckered
    blade, each on its own narrow stalk, spread from one crown at uneven
    angles, the outermost yellowing; and seed spikes standing up from the
    middle on stalks well above them."""
    mat = material("PlantainLeaves", maps, "weeds", WEED_KEYS)
    metre = UNITS_PER_METRE
    objects = []
    for level, (keep, segments, columns) in enumerate([(1.0, 8, 7), (0.7, 4, 5), (0.5, 2, 3)]):
        rng = random.Random(seed)
        builder = Builder()
        count = rng.randint(9, 13)
        for i in range(count):
            yaw = i * 2.39996 + rng.uniform(-0.35, 0.35)
            inner = i / count
            length = rng.uniform(0.13, 0.21) * metre * (1.0 - 0.3 * inner)
            # Uneven: some flat on the ground, some held up.
            # A low rosette (the engine shots: leaves stood up), a few
            # held up off the ground.
            rise = math.radians((rng.uniform(14, 26) if rng.random() < 0.25 else rng.uniform(2, 10)) + 8 * inner)
            # Its tip bent back down to the ground, not into it.
            droop = rise + math.radians(rng.uniform(4, 16))
            look = "plantain2" if inner < 0.15 and rng.random() < 0.4 else f"plantain{rng.randrange(2)}"
            if rng.random() <= keep:
                leaf(builder, weed_rect(look), length, yaw, rise, droop, rng.uniform(-0.5, 0.5), segments, rng, base=(0, 0, -0.003 * metre), widen=1.75, curve=1.2, wave=0.2, waves=rng.uniform(3, 5), cup=0.22, columns=columns)
        for _ in range(spikes):
            yaw = rng.uniform(0, math.tau)
            tall = rng.uniform(0.14, 0.24) * metre
            lean = math.radians(rng.uniform(0, 14))
            foot = (rng.uniform(-0.006, 0.006) * metre, rng.uniform(-0.006, 0.006) * metre, 0.0)
            if level < 2:
                points = stalk(builder, foot, tall, lean, yaw, 0.0017 * metre, rng)
                top, up = points[-1], direction_of(points)
            else:
                top = add(foot, (math.sin(lean) * tall * math.cos(yaw), math.sin(lean) * tall * math.sin(yaw), math.cos(lean) * tall))
                up = (0.0, 0.0, 1.0)
            length = rng.uniform(0.07, 0.12) * metre
            crossed(builder, add(top, scale(up, -length * 0.1)), up, length, length * 128 / 1000 * 1.4, weed_rect("spike"), rng.uniform(0, math.pi))
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def clover(name, maps, leaves, radius, seed, flowers):
    """A patch of white clover creeping over the ground: `leaves` leaves of
    three notched leaflets with a pale chevron, each on its own stalk from
    the creeping stems all over the patch (thickest in its middle), 1.5 to
    8 cm high, the leaflets held at uneven angles, a few browning; and
    white heads of separate florets, browning and turned down underneath,
    on taller stalks."""
    mat = material("CloverLeaves", maps, "weeds", {**WEED_KEYS, "axcenity_sway": 0.4})
    metre = UNITS_PER_METRE
    objects = []
    for level, (share, grow) in enumerate([(1.0, 1.0), (0.45, 1.4), (0.2, 1.9)]):
        rng = random.Random(seed)
        builder = Builder()
        for k in range(leaves):
            distance = radius * rng.random() ** 0.75
            angle = rng.uniform(0, math.tau)
            foot = (distance * math.cos(angle), distance * math.sin(angle), -0.002 * metre)
            edge = distance / radius
            # Most low, a few held up: a carpet, not a stand of stalks.
            tall = (0.01 + 0.05 * rng.random() ** 2) * metre * (1.0 - 0.5 * edge * edge)
            lean = math.radians(rng.uniform(5, 40))
            yaw = rng.uniform(0, math.tau)
            spin = rng.uniform(0, math.tau)
            size = rng.uniform(0.012, 0.02) * metre * grow
            old = rng.random() < 0.08
            keep = rng.random() < share
            if not keep:
                continue
            if level < 2:
                points = stalk(builder, foot, tall, lean, yaw, 0.0009 * metre, rng, 4)
                top = points[-1]
            else:
                top = add(foot, (0.0, 0.0, tall))
            # The leaf as a whole tips one way; each leaflet folds up a little.
            tip_x, tip_y = rng.uniform(-0.35, 0.35), rng.uniform(-0.35, 0.35)
            for j in range(3):
                a = spin + j / 3 * math.tau + rng.uniform(-0.15, 0.15)
                out_dir = (math.cos(a), math.sin(a), 0.0)
                side = (-math.sin(a), math.cos(a), 0.0)
                rise = rng.uniform(-0.1, 0.45) + tip_x * math.cos(a) + tip_y * math.sin(a)
                forward = add(scale(out_dir, math.cos(rise)), (0.0, 0.0, math.sin(rise)))
                up = (forward[1] * side[2] - forward[2] * side[1], forward[2] * side[0] - forward[0] * side[2], forward[0] * side[1] - forward[1] * side[0])
                u0, u1, v0, v1 = weed_rect("clover_old" if old else "clover")
                half = scale(side, size * 0.5)
                rows = []
                for r in range(3):
                    f = r / 2
                    centre = add(top, scale(forward, f * size))
                    fold = scale(up, size * 0.14 * (1 - (2 * f - 1) ** 2))
                    rows.append([add(add(centre, scale(half, -1)), fold), centre, add(add(centre, half), fold)])
                builder.grid(rows, lambda r, c: (u0 + (u1 - u0) * c / 2, v0 + (v1 - v0) * r / 2))
        for k in range(flowers):
            distance = radius * 0.7 * math.sqrt(rng.random())
            angle = rng.uniform(0, math.tau)
            base = (distance * math.cos(angle), distance * math.sin(angle), 0.0)
            yaw = rng.uniform(0, math.tau)
            # Uneven: some held up, some low among the leaves, a few
            # leaning far over.
            tall = (0.025 + 0.085 * rng.random() ** 1.5) * metre
            lean = math.radians(rng.uniform(0, 20) + (35 if rng.random() < 0.3 else 0))
            if level < 2:
                points = stalk(builder, base, tall, lean, yaw, 0.0012 * metre, rng)
                top, up = points[-1], direction_of(points)
            else:
                top, up = add(base, (0.0, 0.0, tall)), (0.0, 0.0, 1.0)
            size = rng.uniform(0.026, 0.032) * metre * grow ** 0.4
            crossed(builder, add(top, scale(up, -size * 0.42)), up, size, size, weed_rect("clover_flower"), rng.uniform(0, math.pi), 3 if level < 2 else 2)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def meadow_grass(name, maps, seed, heads):
    """Annual meadow grass, the soft tuft in every path crack and kerb:
    fans of short bright blades arching out from one foot and pale, open,
    pyramid-shaped seed heads on thin stems above them."""
    mat = material("MeadowGrassBlades", maps, "weeds", {**WEED_KEYS, "axcenity_sway": 0.7, "axcenity_flutter": 0.1})
    metre = UNITS_PER_METRE
    objects = []
    for level, (fans, keep, segments) in enumerate([(7, 1.0, 5), (5, 0.6, 3), (4, 0.4, 2)]):
        rng = random.Random(seed)
        builder = Builder()
        for i in range(fans):
            yaw = i / fans * math.tau + rng.uniform(-0.3, 0.3)
            length = rng.uniform(0.08, 0.13) * metre
            rise = math.radians(rng.uniform(45, 75))
            droop = math.radians(rng.uniform(30, 70))
            foot = (math.cos(yaw) * 0.012 * metre, math.sin(yaw) * 0.012 * metre, -0.003 * metre)
            frond(builder, weed_rect(f"blades{rng.randrange(2)}"), length, yaw, rise, droop, rng.uniform(-0.4, 0.4), segments, rng, base=foot, widen=1.0, curve=1.3)
        for k in range(heads):
            if rng.random() > keep:
                continue
            yaw = rng.uniform(0, math.tau)
            tall = rng.uniform(0.1, 0.18) * metre
            lean = math.radians(rng.uniform(5, 35))
            foot = (rng.uniform(-0.01, 0.01) * metre, rng.uniform(-0.01, 0.01) * metre, 0.0)
            if level < 2:
                points = stalk(builder, foot, tall * 0.65, lean, yaw, 0.0008 * metre, rng, 4)
                top, up = points[-1], direction_of(points)
            else:
                top = add(foot, (math.sin(lean) * tall * 0.65 * math.cos(yaw), math.sin(lean) * tall * 0.65 * math.sin(yaw), math.cos(lean) * tall * 0.65))
                up = (0.0, 0.0, 1.0)
            length = tall * 0.5
            crossed(builder, top, up, length, length * 192 / 1000 * 1.6, weed_rect(f"panicle{rng.randrange(2)}"), rng.uniform(0, math.pi))
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def joint_grass(name, maps, seed, tufts, length, heads):
    """Annual meadow grass grown along a crack (a pavement joint, the
    gutter at a kerb): a run of small tufts `length` metres long down the
    model's x, their blades falling out to both sides over the slabs, a few
    seed heads above them. One model a stretch, so a weedy joint is a
    handful of parts rather than a part a tuft."""
    mat = material("MeadowGrassBlades", maps, "weeds", {**WEED_KEYS, "axcenity_sway": 0.7, "axcenity_flutter": 0.1})
    metre = UNITS_PER_METRE
    objects = []
    for level, (blades, keep, segments) in enumerate([(8, 1.0, 2), (5, 0.6, 2), (3, 0.35, 1)]):
        rng = random.Random(seed)
        builder = Builder()
        for t in range(tufts):
            # Evenly down the run with a jitter, thinning to its ends.
            x = ((t + 0.5) / tufts - 0.5 + rng.uniform(-0.3, 0.3) / tufts) * length * metre
            end = 1.0 - abs(x) / (0.5 * length * metre)
            y = rng.uniform(-0.004, 0.004) * metre
            # Each tuft fresher or drier, so a run varies along its length.
            tone = 0 if rng.random() < 0.6 else 1
            for i in range(blades + (1 if end > 0.4 else 0)):
                # Out of the crack, to one side or the other, a few along it.
                side = math.pi / 2 if rng.random() < 0.5 else -math.pi / 2
                yaw = side + rng.uniform(-0.9, 0.9) if rng.random() < 0.8 else rng.choice((0.0, math.pi)) + rng.uniform(-0.4, 0.4)
                size = rng.uniform(0.06, 0.13) * (0.6 + 0.4 * end) * metre
                # Low, spread over the slabs: a crack's grass is a mat
                # seen from above (the first engine views: upright blades
                # read as specks from standing height).
                # Their tips arch down to the slab, not through it (droop
                # past rise sank most of them under it).
                rise = math.radians(rng.uniform(25, 65))
                droop = rise * rng.uniform(0.55, 1.0)
                foot = (x + rng.uniform(-0.012, 0.012) * metre, y, -0.003 * metre)
                frond(builder, weed_rect(f"joint{tone}"), size, yaw, rise, droop, rng.uniform(-0.4, 0.4), segments, rng, base=foot, widen=1.4, curve=1.3)
        for k in range(heads):
            if rng.random() > keep:
                continue
            yaw = rng.uniform(0, math.tau)
            tall = rng.uniform(0.08, 0.15) * metre
            lean = math.radians(rng.uniform(10, 40))
            foot = (rng.uniform(-0.4, 0.4) * length * metre, rng.uniform(-0.004, 0.004) * metre, 0.0)
            if level < 2:
                points = stalk(builder, foot, tall * 0.65, lean, yaw, 0.0008 * metre, rng, 4)
                top, up = points[-1], direction_of(points)
            else:
                top = add(foot, (math.sin(lean) * tall * 0.65 * math.cos(yaw), math.sin(lean) * tall * 0.65 * math.sin(yaw), math.cos(lean) * tall * 0.65))
                up = (0.0, 0.0, 1.0)
            size = tall * 0.5
            crossed(builder, top, up, size, size * 192 / 1000 * 1.6, weed_rect(f"panicle{rng.randrange(2)}"), rng.uniform(0, math.pi))
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def sow_thistle(name, maps, seed, branches):
    """Annual sow thistle, the tall weed of kerbs and wall feet: a basal
    rosette of lobed, spiny-edged leaves, a hollow stem 35 to 60 cm high
    branching near its top, clasping leaves along it getting smaller
    upward, and at every tip a loose cluster of pale yellow heads,
    urn-shaped buds and seed puffs. Far copies keep fewer leaves and heads
    and thinner stems."""
    mat = material("SowThistleLeaves", maps, "weeds", {**WEED_KEYS, "axcenity_sway": 0.65, "axcenity_flutter": 0.08})
    metre = UNITS_PER_METRE
    objects = []
    for level, (keep, segments, columns, sides) in enumerate([(1.0, 6, 7, 5), (0.6, 3, 5, 4), (0.35, 2, 3, 3)]):
        rng = random.Random(seed)
        builder = Builder()
        height = rng.uniform(0.35, 0.6) * metre
        for i in range(rng.randint(6, 9)):
            yaw = i * 2.39996 + rng.uniform(-0.3, 0.3)
            length = rng.uniform(0.12, 0.2) * metre
            if rng.random() <= keep:
                leaf(builder, weed_rect(f"sow{rng.randrange(2)}"), length, yaw, math.radians(rng.uniform(15, 40)), math.radians(rng.uniform(20, 45)), rng.uniform(-0.4, 0.4), segments, rng, base=(0, 0, -0.003 * metre), widen=1.2, wave=0.15, waves=3, cup=0.2, columns=columns)
        # The stem: a gentle curve, thick at its foot.
        lean_yaw = rng.uniform(0, math.tau)
        lean = math.radians(rng.uniform(2, 10))
        stem = []
        for i in range(7):
            t = i / 6
            reach = math.sin(lean) * height * t * t
            stem.append((reach * math.cos(lean_yaw), reach * math.sin(lean_yaw), height * t))
        tube(builder, stem, [0.0045 * metre * (1 - 0.55 * i / 6) for i in range(7)], sides, WEED_STALK_UV, WEED_STALK_V / height)
        tips = [(stem[-1], direction_of(stem))]
        # Branches from the upper half.
        for b in range(branches):
            t = rng.uniform(0.66, 0.84)
            i = min(5, round(t * 6))
            start = stem[i]
            yaw = lean_yaw + b * 2.39996 + rng.uniform(-0.4, 0.4)
            angle = math.radians(rng.uniform(20, 40))
            length = height * rng.uniform(0.12, 0.24)
            points = [add(start, (math.sin(angle) * length * f * math.cos(yaw), math.sin(angle) * length * f * math.sin(yaw), math.cos(angle) * length * f + length * 0.15 * f * f)) for f in (0.0, 0.35, 0.7, 1.0)]
            tube(builder, points, [0.0022 * metre * (1 - 0.4 * k / 3) for k in range(4)], max(3, sides - 1), WEED_STALK_UV, WEED_STALK_V / length)
            tips.append((points[-1], direction_of(points)))
        # Clasping, toothed stem leaves all the way up, alternating,
        # smaller upward: a leafy stem, as sow thistle is.
        leaves_up = rng.randint(8, 11)
        for k in range(leaves_up):
            t = 0.08 + 0.74 * k / (leaves_up - 1) + rng.uniform(-0.03, 0.03)
            f = t * 6
            i = min(5, int(f))
            p = tuple(stem[i][c] + (stem[i + 1][c] - stem[i][c]) * (f - i) for c in range(3))
            yaw = lean_yaw + k * 2.39996 + rng.uniform(-0.3, 0.3)
            length = rng.uniform(0.09, 0.16) * metre * (1 - 0.45 * t)
            if rng.random() <= keep:
                leaf(builder, weed_rect("sow_stem"), length, yaw, math.radians(rng.uniform(20, 50)), math.radians(rng.uniform(25, 55)), rng.uniform(-0.4, 0.4), max(2, segments // 2 + 1), rng, base=p, widen=1.05, wave=0.14, waves=2.5, cup=0.25, columns=columns)
        # A loose cluster at every tip: open heads, buds, a puff or two.
        for top, up in tips:
            for h in range(rng.randint(3, 6)):
                if level > 0 and rng.random() > keep + 0.2:
                    continue
                yaw = rng.uniform(0, math.tau)
                angle = math.radians(rng.uniform(15, 50))
                tall = rng.uniform(0.02, 0.05) * metre
                end = add(top, (math.sin(angle) * tall * math.cos(yaw), math.sin(angle) * tall * math.sin(yaw), math.cos(angle) * tall))
                if level < 2:
                    tube(builder, [top, end], [0.0012 * metre, 0.001 * metre], 3, WEED_STALK_UV, WEED_STALK_V / tall)
                direction = tuple((end[i] - top[i]) / tall for i in range(3))
                kind = rng.choices(["open", "bud", "puff"], [0.55, 0.32, 0.13])[0]
                turn = rng.uniform(0, math.pi)
                if kind == "open":
                    size = rng.uniform(0.03, 0.038) * metre
                    dome(builder, end, direction, size / 2, size * 0.22, weed_rect("sow_top"), turn, 2, 8)
                    crossed(builder, add(end, scale(direction, -size * 0.45)), direction, size * 0.75, size, weed_rect("sow_side"), turn)
                elif kind == "bud":
                    size = rng.uniform(0.014, 0.02) * metre
                    crossed(builder, add(end, scale(direction, -size * 0.2)), direction, size, size * 0.5, weed_rect("sow_bud"), turn)
                else:
                    size = rng.uniform(0.024, 0.03) * metre
                    crossed(builder, add(end, scale(direction, -size * 0.4)), direction, size, size, weed_rect("sow_puff"), turn, 3 if level < 2 else 2)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


GARDEN_CELLS = {
    # Tall cells, 1000 px high. Hosta leaves: the petiole the lower 42%,
    # the blade above it; two plain greens, two edged in cream.
    "hosta0": (0, 0, 384, 1000),
    "hosta1": (384, 0, 768, 1000),
    "hosta2": (768, 0, 1152, 1000),
    "hosta3": (1152, 0, 1536, 1000),
    # A hosta's flower stalk, its lilac bells along the top 40%.
    "scape": (1536, 0, 1664, 1000),
    # Lavender flower stalks, the spike the top quarter.
    "spike0": (1664, 0, 1760, 1000),
    "spike1": (1760, 0, 1856, 1000),
    # Fountain grass plumes, the bottlebrush the top 17%.
    "plume0": (1856, 0, 1952, 1000),
    "plume1": (1952, 0, 2048, 1000),
    # Fountain grass blades, three or four fine blades to a card.
    "blades0": (0, 1000, 128, 2000),
    "blades1": (128, 1000, 256, 2000),
    "blades2": (256, 1000, 384, 2000),
    "blades3": (384, 1000, 512, 2000),
    # Lavender shoots: a stem in narrow grey-green leaves, 500 px high.
    "shoot0": (512, 1000, 672, 1500),
    "shoot1": (672, 1000, 832, 1500),
    "shoot2": (832, 1000, 992, 1500),
    "shoot3": (512, 1500, 672, 2000),
}
GARDEN_SIZE = 2048
# Where a hosta leaf's blade starts along its cell.
HOSTA_BLADE = 0.42


def garden_rect(key):
    """A cell of [`GARDEN_CELLS`] as UVs (u0, u1, v0, v1), v0 its foot."""
    x0, y0, x1, y1 = GARDEN_CELLS[key]
    return (x0 / GARDEN_SIZE, x1 / GARDEN_SIZE, 1 - y1 / GARDEN_SIZE, 1 - y0 / GARDEN_SIZE)


def garden_maps(out: Path):
    """The bed perennials' pictures, drawn (no scans), with a drawn relief
    for their normal map: hosta leaves, broad and heart-based with a
    pointed tip, eight to ten pairs of deep veins running from the foot
    to the tip parallel to the edge, the blade puckered between them, on
    a channelled stalk (two greens, two edged in cream); a hosta's stalk
    of drooping lilac bells; lavender's stalks with a spike of violet
    whorls, the lower whorls apart; lavender's shoots, a stem crowded with
    narrow grey-green leaves pointing up; fountain grass's fine blades
    and its buff-pink bottlebrush plumes."""
    over = 2
    big = GARDEN_SIZE * over
    colour = np.zeros((big, big, 3), np.float32)
    colour[:] = np.array([84, 110, 56], np.float32) / 255.0
    alpha = np.zeros((big, big), np.float32)
    relief = np.zeros((big, big), np.float32)
    rng = random.Random(131)

    def box(key):
        x0, y0, x1, y1 = GARDEN_CELLS[key]
        return x0 * over, y0 * over, x1 * over, y1 * over

    # Hosta leaves, worked out per pixel in the leaf's own coordinates:
    # t along it from its foot, x across its half width.
    looks = [
        ((52, 92, 40), None),
        ((60, 100, 44), None),
        ((50, 88, 40), (214, 208, 150)),
        ((58, 96, 44), (200, 200, 128)),
    ]
    for k, (green, edge_colour) in enumerate(looks):
        x0, y0, x1, y1 = box(f"hosta{k}")
        w, h = x1 - x0, y1 - y0
        ys, xs = np.mgrid[0:h, 0:w].astype(np.float32)
        t = 1.0 - (ys + 0.5) / h
        x = ((xs + 0.5) / w - 0.5) * 2.0
        s = np.clip((t - HOSTA_BLADE) / (1.0 - HOSTA_BLADE), 0.0, 1.0)
        # A rounded heart at its foot (its two lobes coming down past the
        # stalk's top, a notch between them), widest a third of the way
        # up, then drawn out to a pointed tip; each leaf a little lopsided.
        s = (t - HOSTA_BLADE) / (1.0 - HOSTA_BLADE)
        lop = rng.uniform(-0.05, 0.05)
        high = np.clip((s - 0.3) / 0.7, 0.0, 1.0)
        half = np.where(s < 0.3, np.sqrt(np.clip(1.0 - ((0.3 - s) / 0.38) ** 2, 0.0, 1.0)), np.cos(np.pi / 2 * high) ** 1.25 * (1.0 - 0.12 * high))
        half = 0.96 * half * (1.0 + lop * np.sign(x))
        notch = (s < 0.03) & (np.abs(x) < 0.6 * (0.03 - s))
        blade = (s > -0.08) & (np.abs(x) <= half) & ~notch
        lobe = np.zeros_like(blade)
        s = np.clip(s, 0.0, 1.0)
        stalk_half = 0.05 + 0.02 * (1 - t / HOSTA_BLADE)
        stalk = (t < HOSTA_BLADE + 0.03) & (np.abs(x) < stalk_half) & (t > 0.004)
        a = (blade | lobe | stalk).astype(np.float32)
        v = np.clip(np.abs(x) / np.maximum(half, 1e-3), 0.0, 1.0)
        pairs = rng.randint(8, 10)
        # The veins run from the foot to the tip, as far from the midrib
        # as the edge is: lines of even v, sunken; the blade between them
        # quilted up, more toward the edge.
        phase = v * pairs
        groove = np.exp(-(((phase - np.round(phase)) / 0.09) ** 2)) * (v > 0.04)
        between = np.sin(np.pi * (phase % 1.0)) ** 2
        quilt = np.sin(s * np.pi * rng.uniform(9, 13) + v * 7.0) * 0.5 + 0.5
        height = np.where(blade | lobe, -0.32 * groove + 0.16 * between * (0.5 + 0.5 * quilt) * (0.4 + 0.6 * v), 0.0)
        mid = np.exp(-((x / 0.035) ** 2))
        height = height - 0.4 * mid * (blade | stalk)
        # Colour: the green, darker along the veins' grooves, lighter on
        # the midrib and stalk, a sheen across the quilting.
        c = np.empty((h, w, 3), np.float32)
        g = np.array(green, np.float32) / 255.0
        c[:] = g
        c *= (1.0 - 0.18 * groove[..., None]) * (0.94 + 0.12 * between[..., None])
        pale = np.array([150, 170, 112], np.float32) / 255.0
        c = c + (pale - c) * (0.55 * mid * (blade | stalk))[..., None]
        c = np.where(stalk[..., None] & ~blade[..., None], g * 0.6 + pale * 0.4, c)
        if edge_colour is not None:
            # A cream edge, uneven in width, feathering into the green in
            # streaks along the veins.
            ragged = 0.78 + 0.04 * np.sin(s * 19.0 + rng.uniform(0, 6)) + 0.02 * np.sin(s * 47.0)
            streak = 0.025 * np.sin(phase * np.pi * 2.0)
            cream = np.clip((v - ragged - streak) / 0.035, 0.0, 1.0) * blade
            e = np.array(edge_colour, np.float32) / 255.0
            c = c + (e - c) * cream[..., None]
        colour[y0:y1, x0:x1] = np.where(a[..., None] > 0, c, colour[y0:y1, x0:x1])
        alpha[y0:y1, x0:x1] = np.maximum(alpha[y0:y1, x0:x1], a)
        relief[y0:y1, x0:x1] += height

    # The rest are drawn with Pillow on their own layers, then laid in.
    pc = Image.new("RGB", (big, big), (0, 0, 0))
    pa = Image.new("L", (big, big), 0)
    pr = Image.new("L", (big, big), 128)
    paint, cut, lift = ImageDraw.Draw(pc), ImageDraw.Draw(pa), ImageDraw.Draw(pr)

    def shape(points, fill, height=None):
        paint.polygon(points, fill=fill)
        cut.polygon(points, fill=255)
        if height is not None:
            lift.polygon(points, fill=height)

    def blob(cx, cy, rx, ry, fill, height=150):
        paint.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=fill)
        cut.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=255)
        lift.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=height)

    def line(points, fill, width, height=None):
        paint.line(points, fill=fill, width=width)
        cut.line(points, fill=255, width=width)
        if height is not None:
            lift.line(points, fill=height, width=width)

    def vary(c, by):
        return tuple(int(max(0, min(255, v + rng.uniform(-by, by)))) for v in c)

    # A hosta's flower stalk: a bare green stem, then drooping funnel
    # bells, lilac, on short stalks, opening upward from the bottom; buds
    # at the top.
    x0, y0, x1, y1 = box("scape")
    mid = (x0 + x1) / 2
    line([(mid, y1), (mid, y0 + 8 * over)], (96, 124, 66), 4 * over, 140)
    start = y0 + (y1 - y0) * 0.55
    for i in range(24):
        f = i / 23
        y = start - (start - y0 - 14 * over) * f
        side = -1 if i % 2 else 1
        size = (1.0 - 0.5 * f) * 26 * over
        bx = mid + side * size * rng.uniform(0.5, 1.0)
        line([(mid, y), (bx, y + size * 0.3)], (110, 130, 80), 2 * over)
        if f < 0.75:
            # A bell hanging out and down, its mouth flared.
            col = vary((168, 140, 196), 12)
            shape([(bx - size * 0.25, y), (bx + size * 0.25, y), (bx + side * size * 0.15 + size * 0.55, y + size * 1.4), (bx + side * size * 0.15 - size * 0.55, y + size * 1.4)], col, 150)
            paint.line([(bx, y + size * 0.2), (bx + side * size * 0.1, y + size * 1.3)], fill=(190, 170, 214), width=over)
        else:
            blob(bx, y + size * 0.4, size * 0.3, size * 0.55, vary((150, 132, 170), 10))

    # Lavender stalks: a thin square stem, grey-green, and the spike: a
    # dozen whorls of violet calyces and flowers, close at the top, the
    # lowest two or three apart down the stem.
    for key, base_violet in (("spike0", (74, 52, 124)), ("spike1", (84, 60, 136))):
        x0, y0, x1, y1 = box(key)
        mid = (x0 + x1) / 2 + rng.uniform(-3, 3) * over
        line([(mid, y1), (mid, y0 + 6 * over)], (118, 140, 88), 18 * over, 140)
        top = y0 + 8 * over
        spike = (y1 - y0) * 0.2
        whorls = 13
        for i in range(whorls):
            f = i / (whorls - 1)
            y = top + spike * f ** 1.4
            if i >= whorls - 3:
                y = top + spike + (i - whorls + 3) * 34 * over
            r = (x1 - x0) * (0.17 + 0.17 * math.sin(math.pi * min(1.0, f * 1.3)))
            for j in range(9):
                fx = mid + rng.uniform(-r, r)
                fy = y + rng.uniform(-6, 6) * over
                col = vary(base_violet, 16)
                blob(fx, fy, rng.uniform(4, 6.5) * over, rng.uniform(6, 9) * over, col, rng.randint(140, 175))
                if rng.random() < 0.3:
                    blob(fx + rng.uniform(-3, 3) * over, fy - 4 * over, 3.5 * over, 3.5 * over, vary((112, 86, 168), 12), 175)
            # The grey calyx tube under each whorl.
            blob(mid, y + 6 * over, r * 0.45, 4 * over, (104, 96, 120), 140)

    # Fountain grass plumes: a fine stem, then a bottlebrush of bristles
    # standing out every way, buff with a pink-purple cast, fuller in the
    # middle, nodding toward its tip.
    for key, tint in (("plume0", (164, 152, 130)), ("plume1", (158, 140, 128))):
        x0, y0, x1, y1 = box(key)
        mid = (x0 + x1) / 2
        line([(mid, y1), (mid, y0 + 6 * over)], (132, 140, 92), 7 * over, 140)
        top, length = y0 + 6 * over, (y1 - y0) * 0.17
        for i in range(1100):
            f = rng.random()
            y = top + length * f
            reach = (x1 - x0) * 0.48 * (0.35 + 0.65 * math.sin(math.pi * (0.15 + 0.85 * f)) ** 0.6) * rng.uniform(0.5, 1.0)
            a = rng.uniform(-1.0, 1.0)
            ex, ey = mid + a * reach, y - abs(a) * reach * 0.35
            col = vary(tint, 18)
            line([(mid + a * 2 * over, y), (ex, ey)], col, 2 * over, 150)
            if rng.random() < 0.5:
                blob(mid + a * reach * 0.3, y, 2.2 * over, 3 * over, vary((170, 140, 130), 14), 150)

    # Fountain grass blades: three or four fine blades from the card's
    # foot, nearly parallel, tapering to fine tips, a paler midrib; a few
    # tipped buff where they've begun to dry.
    for k in range(4):
        x0, y0, x1, y1 = box(f"blades{k}")
        n = 3 if k % 2 else 4
        for b in range(n):
            foot_x = (x0 + x1) / 2 + (b - (n - 1) / 2) * 7 * over
            top_x = x0 + (x1 - x0) * (0.12 + 0.76 * (b + rng.uniform(0.1, 0.9)) / n)
            top_y = y0 + rng.uniform(0.0, 0.18) * (y1 - y0)
            width = rng.uniform(7, 10) * over
            green = vary((70, 104, 44), 10)
            pts_l, pts_r = [], []
            for i in range(25):
                f = i / 24
                px = foot_x + (top_x - foot_x) * f
                py = y1 - (y1 - top_y) * f
                half = width / 2 * (1 - f ** 2.2) + over * 0.5
                pts_l.append((px - half, py))
                pts_r.append((px + half, py))
            shape(pts_l + pts_r[::-1], green, 150)
            line([(foot_x, y1), (top_x, top_y + 20 * over)], (110, 138, 78), over, 120)
            if rng.random() < 0.4:
                cut_at = rng.uniform(0.7, 0.85)
                py = y1 - (y1 - top_y) * cut_at
                px = foot_x + (top_x - foot_x) * cut_at
                tip_l = [p for p in pts_l if p[1] <= py]
                tip_r = [p for p in pts_r if p[1] <= py]
                if len(tip_l) > 1:
                    shape(tip_l + tip_r[::-1], vary((150, 140, 90), 10), 150)

    # Lavender shoots: a thin stem with narrow, grey-green leaves crowded
    # along it, pointing up at 20 to 45 degrees, in tufts at the joints,
    # longest low down; greyer and felted toward the top.
    for k in range(4):
        x0, y0, x1, y1 = box(f"shoot{k}")
        mid = (x0 + x1) / 2
        line([(mid, y1), (mid + rng.uniform(-6, 6) * over, y0 + 10 * over)], (96, 104, 80), 3 * over, 140)
        for i in range(340):
            f = rng.random() ** 0.8
            y = y1 - (y1 - y0 - 12 * over) * f
            side = rng.choice((-1, 1))
            angle = math.radians(rng.uniform(8, 32)) * (1 - 0.3 * f)
            length = (x1 - x0) * rng.uniform(0.2, 0.4) * (1.0 - 0.35 * f)
            ex = mid + side * math.sin(angle) * length
            ey = y - math.cos(angle) * length
            # Fine and grey (wide and green, the mound read as a yucca).
            w = rng.uniform(2.6, 4.0) * over
            ox, oy = math.cos(angle) * w * side, math.sin(angle) * w
            col = vary((128 + 16 * f, 144 + 12 * f, 118 + 12 * f), 7)
            shape([(mid - ox * 0.5, y + oy * 0.5), (mid + ox * 0.5, y - oy * 0.5), (ex, ey)], col, 150)

    # Lay the drawn layer over the hosta leaves.
    drawn_a = np.asarray(pa, np.float32) / 255.0
    drawn_c = np.asarray(pc, np.float32) / 255.0
    drawn_r = np.asarray(pr, np.float32) / 255.0 - 0.5
    colour = np.where(drawn_a[..., None] > 0.5, drawn_c, colour)
    relief = np.where(drawn_a > 0.5, drawn_r, relief)
    alpha = np.maximum(alpha, drawn_a)

    def down(img):
        return np.asarray(Image.fromarray(np.clip(img * 255.0, 0, 255).astype(np.uint8)).resize((GARDEN_SIZE, GARDEN_SIZE), Image.LANCZOS), np.float32) / 255.0

    c = down(colour)
    a = down(alpha)
    height = down(np.clip(relief + 0.5, 0.0, 1.0)) - 0.5
    # A little darker toward each shape's rim and a low dome across it,
    # as the weeds have.
    a8 = Image.fromarray((a * 255).astype(np.uint8))
    rim = np.asarray(a8.filter(ImageFilter.GaussianBlur(5)), np.float32) / 255.0
    c = c * (0.86 + 0.14 * rim[..., None])
    dome = np.asarray(a8.filter(ImageFilter.GaussianBlur(6)), np.float32) / 255.0
    soft = np.asarray(Image.fromarray(np.clip((height + 0.5) * 255, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(4)), np.float32) / 255.0 - 0.5
    c = np.clip(c * (1.0 + 0.6 * soft[..., None]), 0.0, 1.0)
    height = np.asarray(Image.fromarray(np.clip((height + 0.5) * 255, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.5)), np.float32) / 255.0 - 0.5
    height = height * 0.8 + dome * 0.2
    dy, dx = np.gradient(height)
    strength = 8.0
    n = np.stack([-dx * strength, dy * strength, np.ones_like(dx)], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    a = np.where(a > 0.5, 1.0, 0.0)
    save_png(out / "garden_color.png", bleed(c, a, 8), a)
    save_jpg(out / "garden_normal.jpg", n * 0.5 + 0.5)
    # Matte; a hosta's blade a little waxier.
    rough = np.full((GARDEN_SIZE, GARDEN_SIZE), 0.76, np.float32)
    for k in range(4):
        x0, y0, x1, y1 = GARDEN_CELLS[f"hosta{k}"]
        rough[y0:y1, x0:x1] = 0.6
    save_jpg(out / "garden_orm.jpg", orm(np.clip(0.85 + height * 0.6, 0.5, 1.0), rough))


GARDEN_KEYS = {"axcenity_sway": 0.45, "axcenity_flutter": 0.06, "axcenity_translucency": 0.35}


def hosta(name, maps, seed, leaves, looks, scapes):
    """A hosta clump: `leaves` broad, heart-based, deeply veined leaves on
    long channelled stalks, rising from one crown and arching out so the
    blades overlap into a low mound (60 cm across, 35 cm high), the inner
    ones smaller and more upright, the outer ones lower and longer, each
    cupped and its edge waving; `scapes` flower stalks of lilac bells
    standing above it. `looks` are the leaf cells it draws from."""
    mat = material(f"{name}Leaves", maps, "garden", {**GARDEN_KEYS, "axcenity_sway": 0.35, "axcenity_flutter": 0.04})
    metre = UNITS_PER_METRE
    objects = []
    for level, (keep, segments, columns) in enumerate([(1.0, 8, 7), (0.6, 4, 5), (0.35, 2, 3)]):
        rng = random.Random(seed)
        builder = Builder()
        for i in range(leaves):
            inner = 1.0 - i / leaves
            yaw = i * 2.39996 + rng.uniform(-0.2, 0.2)
            # Stalks stand steep and the blades arch out and over, so the
            # leaves stack into a deep mound (at a low rise they lay out
            # flat, a star).
            length = rng.uniform(0.36, 0.5) * metre * (1.0 - 0.4 * inner)
            rise = math.radians(rng.uniform(42, 54) + 36 * inner)
            droop = rise + math.radians(rng.uniform(58, 78) - 38 * inner)
            look = looks[rng.randrange(len(looks))]
            roll = rng.uniform(-0.35, 0.35)
            foot = (math.cos(yaw) * 0.04 * metre * (1.0 - inner), math.sin(yaw) * 0.04 * metre * (1.0 - inner), -0.005 * metre)
            if rng.random() <= keep:
                leaf(builder, garden_rect(look), length, yaw, rise, droop, roll, segments, rng, base=foot, widen=1.4 / max(keep, 0.5) ** 0.35, curve=2.6, wave=0.08, waves=rng.uniform(3, 5), cup=0.14, columns=columns)
        for k in range(scapes):
            yaw = rng.uniform(0, math.tau)
            tall = rng.uniform(0.5, 0.62) * metre
            lean = math.radians(rng.uniform(4, 16))
            up = (math.sin(lean) * math.cos(yaw), math.sin(lean) * math.sin(yaw), math.cos(lean))
            foot = (rng.uniform(-0.03, 0.03) * metre, rng.uniform(-0.03, 0.03) * metre, 0.0)
            crossed(builder, foot, up, tall, tall * 128 / 1000 * 1.2, garden_rect("scape"), rng.uniform(0, math.pi), 2 if level < 2 else 1)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def lavender(name, maps, seed, shoots, spikes, width):
    """English lavender as a bed edging plant: a rounded mound `width`
    across of upright, grey-green shoots crowded with narrow leaves
    (about 35 cm high), and above it `spikes` slender stalks with violet
    flower spikes, leaning out a little more toward the mound's edge, to
    about 60 cm. Evergreen: grey-green all winter."""
    mat = material(f"{name}Leaves", maps, "garden", {**GARDEN_KEYS, "axcenity_sway": 0.5, "axcenity_flutter": 0.08, "axcenity_translucency": 0.3, "axcenity_evergreen": 1.0})
    metre = UNITS_PER_METRE
    radius = width / 2
    objects = []
    for level, (keep, segments, wider, cards) in enumerate([(1.0, 2, 1.0, 2), (0.4, 2, 1.6, 2), (0.15, 1, 2.6, 1)]):
        rng = random.Random(seed)
        builder = Builder()
        every = max(1, round(1 / keep))
        # The woody frame inside is a low dome; shoots stand out of it
        # every way along its surface, so the leaves make a round mound
        # (from one point they made a spiky fan, an agave).
        inner_r, inner_h = radius * 0.5, 0.1 * metre
        for i in range(shoots):
            yaw = rng.uniform(0, math.tau)
            # Up the dome: more round its sides than on its top, so the
            # mound reaches out low (it pinched in at its foot).
            up_angle = math.asin(rng.random() ** 0.7)
            foot = (
                math.cos(yaw) * math.cos(up_angle) * inner_r,
                math.sin(yaw) * math.cos(up_angle) * inner_r,
                math.sin(up_angle) * inner_h - 0.01 * metre,
            )
            # Out along the dome, leaning up toward the light.
            rise = min(math.radians(88), up_angle * 0.8 + math.radians(rng.uniform(16, 36)))
            # Short: the long leaves dominated the flowers.
            length = rng.uniform(0.09, 0.14) * metre
            droop = math.radians(rng.uniform(4, 18))
            if i % every == 0:
                frond(builder, garden_rect(f"shoot{rng.randrange(4)}"), length, yaw, rise, droop, rng.uniform(-0.6, 0.6), segments, rng, base=foot, widen=0.85 * wider)
        for k in range(spikes):
            # Thin bare stems from the middle of the mound, fanning out a
            # little and carrying the spikes well above the leaves, as a
            # flowering lavender does (spikes in the leaves read as purple
            # tips on a yucca).
            yaw = rng.uniform(0, math.tau)
            out = math.sqrt(rng.random())
            foot = (
                math.cos(yaw) * out * radius * 0.35,
                math.sin(yaw) * out * radius * 0.35,
                rng.uniform(0.04, 0.1) * metre,
            )
            lean = math.radians(3 + 30 * out + rng.uniform(-4, 4))
            up = (math.sin(lean) * math.cos(yaw), math.sin(lean) * math.sin(yaw), math.cos(lean))
            tall = rng.uniform(0.34, 0.48) * metre
            if k % every == 0:
                crossed(builder, foot, up, tall, tall * 96 / 1000 * 0.8 * wider, garden_rect(f"spike{rng.randrange(2)}"), rng.uniform(0, math.pi), cards)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def fountain_grass(name, maps, seed, blades, plumes):
    """Fountain grass (Pennisetum 'Hameln' size): a dense clump of fine
    blades, up to 70 cm long, standing up from a narrow crown and arching
    over every way into a fountain about a metre across, a few tipped
    buff; and `plumes` buff-pink bottlebrush plumes on fine stems arching
    out above the blades to about 80 cm. Turns straw in autumn, as it
    does."""
    mat = material(f"{name}Blades", maps, "garden", {**GARDEN_KEYS, "axcenity_sway": 0.65, "axcenity_flutter": 0.12, "axcenity_translucency": 0.4})
    metre = UNITS_PER_METRE
    objects = []
    for level, (keep, segments, wider, crossed_plumes) in enumerate([(1.0, 6, 1.0, True), (0.45, 3, 1.5, True), (0.22, 2, 2.4, False)]):
        rng = random.Random(seed)
        builder = Builder()
        every = max(1, round(1 / keep))
        for i in range(blades):
            yaw = rng.uniform(0, math.tau)
            d = 0.14 * metre * math.sqrt(rng.random()) / 2
            base = (d * math.cos(yaw), d * math.sin(yaw), -0.005 * metre)
            length = rng.uniform(0.5, 0.8) * metre
            rise = math.radians(rng.uniform(42, 84))
            droop = math.radians(rng.uniform(80, 150))
            if i % every == 0:
                frond(builder, garden_rect(f"blades{rng.randrange(4)}"), length, yaw, rise, droop, rng.uniform(-0.5, 0.5), segments, rng, base=base, widen=wider, curve=1.25)
        for k in range(plumes):
            yaw = rng.uniform(0, math.tau)
            d = 0.06 * metre * math.sqrt(rng.random())
            base = (d * math.cos(yaw), d * math.sin(yaw), 0.0)
            # Lengths and angles spread wide, so the heads nod at every
            # height among the blades (alike, they stood in a ring).
            length = rng.uniform(0.36, 0.74) * metre
            rise = math.radians(rng.uniform(40, 86))
            droop = math.radians(rng.uniform(35, 100))
            look = garden_rect(f"plume{rng.randrange(2)}")
            if k % every == 0:
                frond(builder, look, length, yaw, rise, droop, 0.0, segments, rng, base=base, widen=0.6 * min(wider, 1.8), curve=1.8)
                if crossed_plumes:
                    frond(builder, look, length, yaw, rise, droop, math.pi / 2, segments, rng, base=base, widen=0.6 * min(wider, 1.8), curve=1.8)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


# ------------------------------------------------------------ pots and pot plants

# The pot plants' atlas (`potplants`, cut out): zonal geranium leaves on
# their stalks (cells 256 wide, 512 high, the blade the top half) and
# flower heads on their stalks.
POT_PLANT_CELLS = {
    "geranium0": (0, 0, 256, 512),
    "geranium1": (256, 0, 512, 512),
    "geranium2": (512, 0, 768, 512),
    "umbel0": (768, 0, 1024, 512),
    "umbel1": (0, 512, 256, 1024),
    "umbel2": (256, 512, 512, 1024),
    "head0": (512, 512, 768, 768),
    "head1": (768, 512, 1024, 768),
}
POT_PLANT_SIZE = 1024

# The pots' atlas (`pots`, solid): fired clay, grey fibreclay and the
# potting soil on top, each a 512 tile.
POT_CELLS = {
    "clay": (0, 0, 512, 512),
    "fibreclay": (512, 0, 1024, 512),
    "soil": (0, 512, 512, 1024),
    "clay_rim": (512, 512, 1024, 1024),
}
POT_SIZE = 1024


def pot_plant_rect(key):
    x0, y0, x1, y1 = POT_PLANT_CELLS[key]
    return (x0 / POT_PLANT_SIZE, x1 / POT_PLANT_SIZE, 1 - y1 / POT_PLANT_SIZE, 1 - y0 / POT_PLANT_SIZE)


def pot_rect(key):
    x0, y0, x1, y1 = POT_CELLS[key]
    return (x0 / POT_SIZE, x1 / POT_SIZE, 1 - y1 / POT_SIZE, 1 - y0 / POT_SIZE)


def relief_normal(height, strength):
    dy, dx = np.gradient(height)
    n = np.stack([-dx * strength, dy * strength, np.ones_like(dx)], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return n * 0.5 + 0.5


def pot_plant_maps(out: Path):
    """Zonal geranium (pelargonium) leaves, drawn: round and scalloped,
    shallowly cupped, with a dark horseshoe zone a little in from the edge
    and fine veins from the stalk; three greens. And its flower heads: a
    round cluster of five-petalled florets on a long bare stalk, scarlet,
    cerise pink and salmon, a few buds among them."""
    over = 2
    big = POT_PLANT_SIZE * over
    colour = np.zeros((big, big, 3), np.float32)
    colour[:] = np.array([70, 104, 46], np.float32) / 255.0
    alpha = np.zeros((big, big), np.float32)
    relief = np.zeros((big, big), np.float32)
    rng = random.Random(211)

    def box(key):
        x0, y0, x1, y1 = POT_PLANT_CELLS[key]
        return x0 * over, y0 * over, x1 * over, y1 * over

    # Fresh mid greens (darker olive ones read as old leaves), the zone a
    # soft bronze.
    greens = [((84, 136, 56), (96, 92, 50)), ((76, 128, 52), (90, 86, 46)), ((94, 146, 64), (104, 98, 54))]
    for k, (green, zone) in enumerate(greens):
        x0, y0, x1, y1 = box(f"geranium{k}")
        w, h = x1 - x0, y1 - y0
        ys, xs = np.mgrid[0:h, 0:w].astype(np.float32)
        # The blade's middle (where the stalk meets it) a quarter of the
        # way down, the stalk below to the cell's foot.
        cx, cy, R = w / 2, h * 0.26, w * 0.46
        dx, dy = xs - cx, ys - cy
        r = np.sqrt(dx * dx + dy * dy) / R
        theta = np.arctan2(dx, dy)  # 0 pointing down, at the stalk
        # Scalloped, with a narrow notch at the stalk.
        # Ruffled: seven shallow lobes, each finely toothed.
        edge = 1.0 + 0.07 * np.cos(7 * theta + k) + 0.025 * np.cos(23 * theta + 2 * k) - 0.6 * np.exp(-(theta / 0.18) ** 2)
        blade = r < edge
        g = np.array(green, np.float32)
        z = np.array(zone, np.float32)
        rr = r / np.maximum(edge, 0.2)
        # The horseshoe: a soft dark band, broken at the notch.
        band = np.exp(-((rr - 0.62) / 0.1) ** 2) * (1.0 - np.exp(-(theta / 0.5) ** 2)) * 0.45
        veins = np.abs(np.sin(theta * 4.5)) ** 18 * (rr > 0.08)
        c = g[None, None, :] * (1.0 - band[..., None]) + z[None, None, :] * band[..., None]
        c = c * (1.0 - 0.12 * veins[..., None]) * (0.9 + 0.12 * rr[..., None])
        noise = np.asarray(Image.fromarray((np.random.RandomState(k).rand(h // 8, w // 8) * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC), np.float32) / 255.0
        c = c * (0.94 + 0.12 * noise[..., None])
        height = (1.0 - rr) * 0.25 - veins * 0.12 + 0.08 * np.cos(7 * theta + k) * rr
        # The stalk.
        stalk = (np.abs(xs - cx) < 3.5 * over) & (ys > cy) & (ys < h - 2)
        cell_a = np.where(blade | stalk, 1.0, 0.0)
        cell_c = np.where(stalk[..., None] & ~blade[..., None], np.array([96, 122, 66], np.float32)[None, None, :], c) / 255.0
        colour[y0:y1, x0:x1] = np.where(cell_a[..., None] > 0, cell_c, colour[y0:y1, x0:x1])
        alpha[y0:y1, x0:x1] = cell_a
        relief[y0:y1, x0:x1] = np.where(blade, height, 0.0)

    pc = Image.new("RGB", (big, big), (0, 0, 0))
    pa = Image.new("L", (big, big), 0)
    pr = Image.new("L", (big, big), 128)
    paint, cut, lift = ImageDraw.Draw(pc), ImageDraw.Draw(pa), ImageDraw.Draw(pr)

    def blob(cx, cy, rx, ry, fill, height=150):
        paint.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=fill)
        cut.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=255)
        lift.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=height)

    def vary(c, by):
        return tuple(int(max(0, min(255, v + rng.uniform(-by, by)))) for v in c)

    reds = [(204, 34, 40), (214, 58, 118), (232, 104, 86)]
    for k, red in enumerate(reds):
        x0, y0, x1, y1 = box(f"umbel{k}")
        w, h = x1 - x0, y1 - y0
        cx, cy = (x0 + x1) / 2, y0 + h * 0.2
        paint.line([(cx, y1), (cx, cy)], fill=(96, 124, 64), width=5 * over)
        cut.line([(cx, y1), (cx, cy)], fill=255, width=5 * over)
        R = w * 0.42
        # Florets over a dome: the far ones darker and smaller.
        # Florets 2.5 to 3 cm across, packed in a ball.
        for i in range(20):
            a = rng.uniform(0, math.tau)
            d = R * math.sqrt(rng.random()) * 0.8
            fx, fy = cx + math.cos(a) * d, cy + math.sin(a) * d * 0.85
            depth = 1.0 - d / R
            size = w * rng.uniform(0.12, 0.15) * (0.85 + 0.25 * depth)
            base = vary(red, 14)
            shade = 0.78 + 0.3 * depth
            col = tuple(int(min(255, v * shade)) for v in base)
            for p in range(5):
                pa_ = a + p / 5 * math.tau + rng.uniform(-0.2, 0.2)
                px, py = fx + math.cos(pa_) * size * 0.55, fy + math.sin(pa_) * size * 0.55
                blob(px, py, size * 0.5, size * 0.5, col, 150 + int(30 * depth))

    # The heads from above: a round dome of 17 florets 2.5 to 3 cm, five
    # overlapping petals each, packed edge to edge, darker toward the rim
    # and in the folds between them; no pale eyes (from a few metres they
    # read as white dots).
    for k, red in enumerate([reds[0], (196, 30, 36)]):
        x0, y0, x1, y1 = box(f"head{k}")
        w = x1 - x0
        cx, cy, R = (x0 + x1) / 2, (y0 + y1) / 2, w * 0.47
        spots = []
        # Packed evenly (a sunflower's spiral), a little jittered.
        for i in range(17):
            a = i * 2.39996 + rng.uniform(-0.2, 0.2)
            d = R * 0.78 * math.sqrt((i + 0.5) / 17) * rng.uniform(0.95, 1.03)
            spots.append((d, a))
        spots.sort(reverse=True)
        for d, a in spots:
            fx, fy = cx + math.cos(a) * d, cy + math.sin(a) * d
            depth = 1.0 - d / R
            size = w * rng.uniform(0.17, 0.2)
            col = tuple(int(min(255, v * (0.8 + 0.3 * depth))) for v in vary(red, 12))
            fold = tuple(int(v * 0.8) for v in col)
            for p in range(5):
                pa_ = rng.uniform(0, math.tau) if p == 0 else pa_ + math.tau / 5
                px, py = fx + math.cos(pa_) * size * 0.5, fy + math.sin(pa_) * size * 0.5
                blob(px, py, size * 0.56, size * 0.56, fold, 130)
                blob(px, py, size * 0.48, size * 0.48, col, 150 + int(40 * depth))

    drawn_a = np.asarray(pa, np.float32) / 255.0
    drawn_c = np.asarray(pc, np.float32) / 255.0
    drawn_r = np.asarray(pr, np.float32) / 255.0 - 0.5
    colour = np.where(drawn_a[..., None] > 0.5, drawn_c, colour)
    relief = np.where(drawn_a > 0.5, drawn_r, relief)
    alpha = np.maximum(alpha, drawn_a)

    def down(img):
        return np.asarray(Image.fromarray(np.clip(img * 255.0, 0, 255).astype(np.uint8)).resize((POT_PLANT_SIZE, POT_PLANT_SIZE), Image.LANCZOS), np.float32) / 255.0

    c = down(colour)
    a = down(alpha)
    height = down(np.clip(relief + 0.5, 0.0, 1.0)) - 0.5
    a = np.where(a > 0.5, 1.0, 0.0)
    save_png(out / "potplants_color.png", bleed(c, a, 8), a)
    save_jpg(out / "potplants_normal.jpg", relief_normal(height, 6.0))
    save_jpg(out / "potplants_orm.jpg", orm(np.clip(0.85 + height * 0.6, 0.5, 1.0), np.full_like(height, 0.72)))


def pot_maps(out: Path):
    """The pots' tiles, drawn: fired terracotta, orange-brown and a little
    mottled, with the faint rings of its throwing and pale lime bloom
    rising from its foot; a grey fibreclay, finely speckled; dark potting
    soil, crumbly, with a few grains of grit and bark."""
    n = POT_SIZE
    colour = np.zeros((n, n, 3), np.float32)
    height = np.zeros((n, n), np.float32)
    rough = np.full((n, n), 0.85, np.float32)
    rs = np.random.RandomState(7)

    def noise(w, h, cells):
        small = rs.rand(max(2, h // cells), max(2, w // cells))
        return np.asarray(Image.fromarray((small * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC), np.float32) / 255.0

    for key, base, rings, bloom in (("clay", (172, 88, 56), 1.0, 1.0), ("clay_rim", (180, 96, 62), 0.4, 0.3)):
        x0, y0, x1, y1 = POT_CELLS[key]
        w, h = x1 - x0, y1 - y0
        ys = np.mgrid[0:h, 0:w][0].astype(np.float32) / h
        mottle = noise(w, h, 32) * 0.6 + noise(w, h, 8) * 0.4
        grain = rs.rand(h, w).astype(np.float32)
        throw = np.sin(ys * 140.0 + noise(w, h, 64) * 3.0) * 0.5 + 0.5
        c = np.array(base, np.float32)[None, None, :] / 255.0 * (0.9 + 0.16 * mottle[..., None] + 0.04 * grain[..., None])
        # Lime bloom: chalky and patchy, thickest just under and over the
        # rim (ys runs from the foot's middle, 0, up the side and over the
        # rim, about 0.8 to 0.93, and down inside), where water dries.
        near_rim = np.exp(-((ys - 0.84) / 0.12) ** 2)
        patch = np.clip((noise(w, h, 24) * 0.7 + noise(w, h, 6) * 0.3 - 0.35) * 2.6, 0.0, 1.0) * near_rim * bloom
        c = c * (1.0 - 0.6 * patch[..., None]) + np.array([0.84, 0.82, 0.74])[None, None, :] * 0.6 * patch[..., None]
        colour[y0:y1, x0:x1] = c
        height[y0:y1, x0:x1] = throw * 0.06 * rings + grain * 0.02 + mottle * 0.05
        rough[y0:y1, x0:x1] = 0.88
    x0, y0, x1, y1 = POT_CELLS["fibreclay"]
    w, h = x1 - x0, y1 - y0
    speck = rs.rand(h, w).astype(np.float32)
    cloud = noise(w, h, 48)
    c = np.array([118, 120, 118], np.float32)[None, None, :] / 255.0 * (0.92 + 0.1 * cloud[..., None])
    c = np.where(speck[..., None] > 0.985, c * 0.6, c)
    c = np.where(speck[..., None] < 0.01, np.minimum(c * 1.3, 1.0), c)
    colour[y0:y1, x0:x1] = c
    height[y0:y1, x0:x1] = cloud * 0.04 + speck * 0.01
    rough[y0:y1, x0:x1] = 0.8
    x0, y0, x1, y1 = POT_CELLS["soil"]
    w, h = x1 - x0, y1 - y0
    # Crumbs and clods: coarse, with dark gaps between them.
    crumbs = noise(w, h, 4) * 0.5 + noise(w, h, 12) * 0.3 + noise(w, h, 40) * 0.2
    crumbs = np.clip((crumbs - 0.3) * 1.6, 0.0, 1.0)
    c = np.array([58, 42, 30], np.float32)[None, None, :] / 255.0 * (0.4 + 0.9 * crumbs[..., None])
    grit = rs.rand(h, w) > 0.992
    c = np.where(grit[..., None], np.array([0.55, 0.5, 0.44])[None, None, :], c)
    colour[y0:y1, x0:x1] = c
    height[y0:y1, x0:x1] = crumbs * 0.5
    rough[y0:y1, x0:x1] = 0.95
    Image.fromarray(np.clip(colour * 255 + 0.5, 0, 255).astype(np.uint8)).save(out / "pots_color.png")
    save_jpg(out / "pots_normal.jpg", relief_normal(height, 10.0))
    save_jpg(out / "pots_orm.jpg", orm(np.clip(0.8 + height, 0.5, 1.0), rough))


def lathe(builder, profile, sides, rect, flip=False, wobble=None):
    """A turned shape: `profile` (radius, height) points round the Z axis,
    `sides` round, the cell `rect` wrapped round it once and along the
    profile by its length. `wobble(row, angle, r, z)`, if given, moves each
    point: (r, z) out of true."""
    u0, u1, v0, v1 = rect
    run = [0.0]
    for a, b in zip(profile, profile[1:]):
        run.append(run[-1] + math.dist(a, b))
    total = run[-1] or 1.0
    rows = []
    for i, (r, z) in enumerate(profile):
        row = []
        for k in range(sides + 1):
            a = k / sides * math.tau
            rk, zk = wobble(i, a, r, z) if wobble else (r, z)
            row.append((rk * math.cos(a), rk * math.sin(a), zk))
        rows.append(row)

    def uv_of(row, column):
        return (u0 + (u1 - u0) * column / sides, v1 - (v1 - v0) * run[row] / total)

    builder.grid(rows, uv_of, flip=flip)


def pot(name, maps, profile, soil, sides_levels=(32, 20, 10)):
    """A round pot turned from `profile` (metres: radius, height, from its
    foot's middle, outside up, over the rim and down the inside to the
    soil), its foot closed, and the soil `soil` (radius, height) a low dome
    inside it."""
    mat = material(f"{name}Clay", maps, "pots", {}, cut_out=False)
    soil_mat = material(f"{name}Soil", maps, "pots", {}, cut_out=False)
    metre = UNITS_PER_METRE
    objects = []
    for level, sides in enumerate(sides_levels):
        builder = Builder()
        points = [(r * metre, z * metre) for r, z in profile]

        def clay(row, a, r, z):
            # Hand-thrown: a little out of round and leaning, 2 to 3 mm.
            return r * (1.0 + 0.012 * math.sin(2 * a + 0.7) + 0.007 * math.sin(3 * a + 2.1 + z)), z + 0.002 * metre * math.sin(a + 1.3) * z / max(points[-1][1], 1e-6)

        lathe(builder, [(0.0, 0.0)] + points, sides, pot_rect("clay"), flip=True, wobble=clay)
        suffix = "" if level == 0 else f"_LOD{level}"
        body = builder.add_object(f"{name}{suffix}", mat)
        earth = Builder()
        r, z = soil
        dome = [(r * metre * f, (z + 0.012 * (1 - f * f)) * metre) for f in (0.0, 0.25, 0.45, 0.65, 0.82, 0.93, 1.0)]
        lumps = random.Random(sides)

        def lumpy(row, a, rr, zz):
            # Rough, crumbly soil: up and down by a centimetre, flat at the
            # rim where it meets the clay.
            if 0 < row < len(dome) - 1:
                return rr, zz + lumps.uniform(-0.006, 0.006) * metre
            return rr, zz

        lathe(earth, dome, sides, pot_rect("soil"), flip=True, wobble=lumpy)
        objects.append(joined(body, earth.add_object(f"{name}Soil{suffix}", soil_mat)))
    return objects


def square_planter(name, maps, top, foot_width, high, soil_depth):
    """A tapered square fibreclay planter `top` wide at its rim and
    `foot_width` at its foot, `high` tall (metres), a rim band round its
    top, filled with soil `soil_depth` below the rim."""
    mat = material(f"{name}Clay", maps, "pots", {}, cut_out=False)
    soil_mat = material(f"{name}Soil", maps, "pots", {}, cut_out=False)
    metre = UNITS_PER_METRE
    objects = []
    for level in range(3):
        builder = Builder()
        # The outline, a ring of (half width, height) from the foot up and
        # over the rim, as four straight sides.
        rim = 0.02
        ring = [(0.0, 0.0), (foot_width / 2, 0.0), (top / 2, high - 0.03), (top / 2 + rim, high - 0.03), (top / 2 + rim, high), (top / 2 - 0.02, high), (top / 2 - 0.025, high - soil_depth)]
        rect = pot_rect("fibreclay")
        u0, u1, v0, v1 = rect
        for side in range(4):
            a = side / 4 * math.tau
            fx, fy = math.cos(a), math.sin(a)
            ax, ay = -fy, fx
            rows = []
            for half, z in ring:
                rows.append([((fx * half + ax * half * s) * metre, (fy * half + ay * half * s) * metre, z * metre) for s in (-1.0, 1.0)])

            def uv_of(row, column, rows=rows):
                return (u0 + (u1 - u0) * column, v1 - (v1 - v0) * row / (len(rows) - 1))

            builder.grid(rows, uv_of, flip=True)
        suffix = "" if level == 0 else f"_LOD{level}"
        body = builder.add_object(f"{name}{suffix}", mat)
        earth = Builder()
        h = (top / 2 - 0.025) * metre
        z = (high - soil_depth + 0.005) * metre
        s0, s1, t0, t1 = pot_rect("soil")
        earth.grid([[(-h, -h, z), (h, -h, z)], [(-h, h, z), (h, h, z)]], lambda r, c: (s0 + (s1 - s0) * c, t0 + (t1 - t0) * r))
        objects.append(joined(body, earth.add_object(f"{name}Soil{suffix}", soil_mat)))
    return objects


def geranium(name, maps, seed, leaves, heads):
    """A zonal geranium (pelargonium) as it's grown in a pot: a low, round
    mound of `leaves` round, scalloped, zoned leaves (6 to 10 cm) on stalks
    rising from the middle and holding the blades out level, and `heads`
    round heads of scarlet florets on bare stalks a hand above the leaves.
    Tender: green till the frost, so it keeps its leaves (the seasons don't
    brown it)."""
    mat = material(f"{name}Leaves", maps, "potplants", {"axcenity_sway": 0.35, "axcenity_flutter": 0.06, "axcenity_translucency": 0.3, "axcenity_evergreen": 1.0})
    metre = UNITS_PER_METRE
    objects = []
    for level, (keep, segments, columns) in enumerate([(1.0, 6, 5), (0.55, 4, 3), (0.3, 2, 3)]):
        rng = random.Random(seed)
        builder = Builder()
        for i in range(leaves):
            inner = 1.0 - i / leaves
            yaw = i * 2.39996 + rng.uniform(-0.3, 0.3)
            # A leaf on its stalk is twice the blade's width long.
            # Held out over the pot's rim, the outer ones lowest, the
            # inner ones filling the middle (on long upright stalks they
            # stood up as a bunch).
            # The inner ones on stems branching higher up and held out
            # nearly level, so from above the middle is leaves too (stood
            # up, they showed a hole there).
            length = rng.uniform(0.15, 0.2) * metre * (1.0 - 0.3 * inner)
            rise = math.radians(rng.uniform(16, 32) + 10 * inner)
            droop = rise + math.radians(rng.uniform(8, 26))
            out = rng.uniform(0.0, 0.04) * (1.0 - 0.7 * inner)
            if inner > 0.7:
                # The last few from the far side of the middle, short, so
                # their blades lie over it.
                out = -rng.uniform(0.035, 0.05)
                length *= 0.8
            foot = (math.cos(yaw) * out * metre, math.sin(yaw) * out * metre, (0.01 + rng.uniform(0.06, 0.1) * inner) * metre)
            look = f"geranium{rng.randrange(3)}"
            if rng.random() <= keep:
                leaf(builder, pot_plant_rect(look), length, yaw, rise, droop, rng.uniform(-0.3, 0.3), segments, rng, base=foot, widen=1.45 / max(keep, 0.5) ** 0.3, curve=1.5, wave=0.09, waves=6, cup=0.12, columns=columns)
        colour = 0
        for k in range(heads):
            yaw = rng.uniform(0, math.tau)
            lean = math.radians(rng.uniform(12, 32))
            up = (math.sin(lean) * math.cos(yaw), math.sin(lean) * math.sin(yaw), math.cos(lean))
            # Heads just over the leaves: the side cards for the stalk and
            # the florets' outline, and a dome of florets on top, so each
            # head is round from above as well.
            tall = rng.uniform(0.2, 0.25) * metre
            foot = (math.cos(yaw) * 0.03 * metre, math.sin(yaw) * 0.03 * metre, 0.04 * metre)
            turn = rng.uniform(0, math.pi)
            crossed(builder, foot, up, tall, tall * 0.52, pot_plant_rect(f"umbel{colour}"), turn, 2 if level < 2 else 1)
            top = add(foot, scale(up, tall * 0.8))
            radius = tall * 0.52 * 0.42
            dome(builder, add(top, scale(up, -radius * 0.3)), up, radius, radius * 0.75, pot_plant_rect(f"head{k % 2}"), turn, 3 if level < 2 else 2, 10 if level < 2 else 6)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


# A terracotta pot 34 cm across its rim and 30 cm high: a flared side, a
# rolled rim band, the inside down to the soil 3 cm under the rim.
TERRACOTTA_POT = [(0.12, 0.0), (0.155, 0.245), (0.168, 0.25), (0.172, 0.265), (0.172, 0.295), (0.165, 0.3), (0.152, 0.3), (0.148, 0.27)]
TERRACOTTA_SOIL = (0.148, 0.27)


def export(path: Path):
    bpy = blender()
    for o in bpy.context.scene.objects:
        o.select_set(o.type == "MESH")
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        use_selection=True,
        export_extras=True,
        export_yup=True,
        export_apply=True,
        export_image_format="AUTO",
    )


def build(src: Path, names: list[str]) -> None:
    maps = Path(src) / "baked"
    maps.mkdir(exist_ok=True)
    fronds = lady_fern_maps(maps)
    cells = litter_maps(src, maps)
    young, stalk = seedling_maps(src, maps)
    patches = moss_maps(src, maps)
    cushion_maps(src, maps)
    bilberry_maps(maps)
    wood_sorrel_maps(maps)
    twig_maps(src, maps)
    dry_stem_maps(maps)
    blades = blade_maps(src, maps)
    sprays = spray_maps(src, maps)
    cattail_maps(src, maps)
    duckweed_maps(src, maps)
    cone_maps(src, maps)
    drift = moss_drift_maps(src, maps)
    needle_maps(src, maps)
    bark_chip_maps(src, maps)
    weed_maps(maps)
    garden_maps(maps)
    pot_plant_maps(maps)
    pot_maps(maps)
    grass_keys = {"axcenity_sway": 0.6, "axcenity_flutter": 0.12, "axcenity_translucency": 0.4}
    # Sizes in metres, made into units.
    models = [
        ("Fern", lambda: fern("Fern", maps, fronds, 0.8 * UNITS_PER_METRE, 24, 3)),
        ("FernSmall", lambda: fern("FernSmall", maps, fronds, 0.45 * UNITS_PER_METRE, 16, 5)),
        ("LeafLitter", lambda: litter("LeafLitter", maps, cells, 220, 0.45 * UNITS_PER_METRE, 11)),
        ("LeafLitterWide", lambda: litter("LeafLitterWide", maps, cells, 420, 0.9 * UNITS_PER_METRE, 13, 1.0)),
        ("MossPatch", lambda: moss("MossPatch", maps, patches[0], 0.7 * UNITS_PER_METRE, 17)),
        # The taiga's cushions: one rounded dome of fine shoot tips, 30 cm
        # across and 8 cm high (the round 10 shots: the photographed
        # patch read as lettuce).
        ("MossCushion", lambda: cushion("MossCushion", maps, 0.15 * UNITS_PER_METRE, 0.08 * UNITS_PER_METRE, 21)),
        ("MossPatchLarge", lambda: moss("MossPatchLarge", maps, patches[1], 1.2 * UNITS_PER_METRE, 19)),
        ("OakSeedling", lambda: seedling("OakSeedling", maps, young, stalk, 0.15 * UNITS_PER_METRE, 6, 23)),
        ("SedgeTuft", lambda: tuft("SedgeTuft", maps, "blades", blades, 40, 0.55 * UNITS_PER_METRE, 37, (62, 86), (25, 70), 0.06 * UNITS_PER_METRE, grass_keys, 0.8)),
        # A soft, round tuft (Paul's target, 2026-12-24): many fine blades
        # fountaining out every way, the outer ones arching to the sand.
        ("DuneGrass", lambda: tuft("DuneGrass", maps, "dryblades", blades, 96, 0.36 * UNITS_PER_METRE, 41, (25, 82), (40, 115), 0.06 * UNITS_PER_METRE, {**grass_keys, "axcenity_draw_distance": 260.0}, 0.32, (2.0, 3.2), 14)),
        # A small, low, dry, twiggy bush (Paul's notes, 2026-12-24: a handful of
        # tiny, low scrub tufts across the midground ridges), sparse, drawn
        # out to 300 units (it would go at 200 by its size; at 400, as thick as
        # it is now, the far band was a speckle), the horizon
        # left clear: bare, branching dead twigs with a few thin, dead leaves
        # among them (the round 9 shots: 110 blades made a green tuft), which
        # let little light through; its far levels' blades wider so a few
        # pixels off it's a bush, not a scratch (the round 6 shots).
        ("DuneScrub", lambda: tuft("DuneScrub", maps, "scrubblades", blades, 40, 0.28 * UNITS_PER_METRE, 83, (35, 88), (25, 75), 0.08 * UNITS_PER_METRE, {**grass_keys, "axcenity_translucency": 0.12, "axcenity_draw_distance": 300.0}, 0.24, (3.0, 5.0), 48)),
        ("Cattails", lambda: cattails("Cattails", maps, blades, 18, 3, 1.6 * UNITS_PER_METRE, 43)),
        ("Duckweed", lambda: duckweed("Duckweed", maps, 1.2 * UNITS_PER_METRE, 5, 47)),
        ("MossDrift", lambda: moss("MossDrift", maps, (0.0, 1.0, 0.0, 1.0), 1.6 * UNITS_PER_METRE, 67, "mossdrift", 2.0, drift)),
        ("BarkChips", lambda: bark_chips("BarkChips", maps, 10, 0.65 * UNITS_PER_METRE, 73)),
        ("NeedleCarpet", lambda: needle_carpet("NeedleCarpet", maps, 80, 0.7 * UNITS_PER_METRE, 71)),
        ("PineCones", lambda: pine_cones("PineCones", maps, 7, 0.35 * UNITS_PER_METRE, 53)),
        ("Bilberry", lambda: bilberry("Bilberry", maps, 0.24 * UNITS_PER_METRE, 59, {"axcenity_sway": 0.5, "axcenity_flutter": 0.15, "axcenity_translucency": 0.45})),
        ("SpruceSeedling", lambda: spruce_seedling("SpruceSeedling", maps, sprays, 0.45 * UNITS_PER_METRE, 61)),
        ("Twigs", lambda: twigs("Twigs", maps, 7, 0.4 * UNITS_PER_METRE, 31)),
        ("WoodSorrel", lambda: wood_sorrel("WoodSorrel", maps, 16, 0.14 * UNITS_PER_METRE, 29, 3)),
        # The edge weeds, for walls' and paths' feet (drawn, no scans).
        ("Dandelion", lambda: dandelion("Dandelion", maps, 101, 3, 1, 2)),
        ("Plantain", lambda: plantain("Plantain", maps, 103, 6)),
        ("CloverPatch", lambda: clover("CloverPatch", maps, 90, 0.12 * UNITS_PER_METRE, 107, 3)),
        ("MeadowGrass", lambda: meadow_grass("MeadowGrass", maps, 109, 7)),
        ("SowThistle", lambda: sow_thistle("SowThistle", maps, 113, 4)),
        # The road's crack weeds: a 45 cm run of meadow grass along a joint,
        # dense (from standing height a thin run read as specks).
        ("JointGrass", lambda: joint_grass("JointGrass", maps, 115, 16, 0.45, 4)),
        # The bed perennials of a front garden (drawn, no scans).
        ("Lavender", lambda: lavender("Lavender", maps, 127, 620, 70, 0.55 * UNITS_PER_METRE)),
        ("Hosta", lambda: hosta("Hosta", maps, 137, 52, ["hosta0", "hosta1"], 3)),
        ("HostaVariegated", lambda: hosta("HostaVariegated", maps, 139, 46, ["hosta2", "hosta3"], 2)),
        ("FountainGrass", lambda: fountain_grass("FountainGrass", maps, 149, 170, 40)),
        ("Geranium", lambda: geranium("Geranium", maps, 157, 46, 7)),
        ("TerracottaPot", lambda: pot("TerracottaPot", maps, TERRACOTTA_POT, TERRACOTTA_SOIL)),
        ("SquarePlanter", lambda: square_planter("SquarePlanter", maps, 0.4, 0.34, 0.42, 0.03)),
    ]
    for name, make in models:
        if names and name not in names:
            continue
        reset()
        make()
        export(HERE / f"{name}.glb")
        print(f"wrote {name}.glb")


def main() -> None:
    args = sys.argv[1:]
    if args and args[0] == "--fetch":
        folder = Path(args[1])
        folder.mkdir(parents=True, exist_ok=True)
        fetch(folder)
        args = args[1:]
    if not args:
        sys.exit(__doc__)
    build(Path(args[0]), args[1:])


if __name__ == "__main__":
    main()
