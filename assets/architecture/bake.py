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
    python3 -I assets/architecture/bake.py <download folder> --only honed_granite,...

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
    "dark_walnut_planks": ("ambientcg:WoodFloor064", 1.5, 0.7, (0.10, 0.052, 0.024), 0.45, 0.0),
    "herringbone_parquet": ("polyhaven:herringbone_parquet", 3.4, 0.6, None, 0.5, 0.0),
    "checkerboard_tile": ("ambientcg:Tiles074", 2.1, 0.8, None, 0.3, 0.0),
    "terracotta_tile": ("polyhaven:terracotta_floor_tiles", 2.08, 0.7, (0.36, 0.13, 0.06), 0.7, 0.0),
    "hexagon_mosaic": ("ambientcg:Tiles071", 0.45, 0.8, None, 0.25, 0.0),
    "travertine_slab": ("ambientcg:Travertine009", 1.2, 0.6, None, 0.55, 0.0),
    "low_pile_carpet": ("ambientcg:Carpet016", 1.7, 0.95, (0.62, 0.58, 0.52), 0.95, 0.0),
    "loop_carpet": ("ambientcg:Carpet015", 0.4, 0.95, (0.42, 0.40, 0.37), 0.95, 0.0),
    "garage_epoxy": ("polyhaven:garage_floor", 1.89, 0.95, (0.22, 0.23, 0.24), 0.12, 0.0),
    "vinyl_sheet": ("polyhaven:linoleum_brown", 2.0, 0.9, (0.62, 0.60, 0.56), 0.35, 0.0),
    # Trim & doors. Wood grain runs up each map, as the built-in Wood's
    # does, so a door's is upright and the plan turns pieces lying across.
    "painted_satin_wood": ("polyhaven:white_maple_veneer", 1.0, 0.98, (0.80, 0.79, 0.76), 0.4, 0.0),
    "stained_oak": ("polyhaven:oak_veneer_01", 1.83, 0.6, None, 0.45, 0.0),
    "dark_walnut": ("polyhaven:american_walnut_veneer", 1.0, 0.6, (0.10, 0.052, 0.024), 0.4, 0.0),
    # Counters & wet areas.
    "honed_quartz": ("ambientcg:Marble021", 1.2, 0.8, None, 0.35, 0.0),
    "soapstone": ("ambientcg:Marble016", 1.2, 0.6, None, 0.5, 0.0),
    "terrazzo": ("ambientcg:Terrazzo005", 0.6, 0.9, None, 0.3, 0.0),
    # Porch & site.
    "deck_boards": ("polyhaven:wood_floor_deck", 1.8, 0.85, (0.30, 0.18, 0.09), 0.6, 0.0),
    "stamped_concrete": ("polyhaven:stone_pathway", 1.95, 1.0, (0.36, 0.32, 0.27), 0.7, 0.0),
    "bluestone_flagstone": ("polyhaven:slate_driveway", 2.09, 0.5, None, 0.65, 0.0),
    "brick_pavers": ("polyhaven:brick_floor_02", 1.87, 0.6, (0.30, 0.12, 0.07), 0.75, 0.0),
    "pea_gravel": ("polyhaven:gravel_floor_02", 2.0, 0.8, None, 0.8, 0.0),
    "poured_concrete": ("polyhaven:concrete_wall_006", 2.0, 0.8, (0.47, 0.455, 0.42), 0.8, 0.0),
    "formed_concrete": ("polyhaven:concrete_wall_008", 2.71, 0.3, (0.45, 0.44, 0.415), 0.8, 0.0),
    "honed_granite": ("ambientcg:Granite002A", 1.0, 0.85, None, 0.6, 0.0),
    "new_deck_boards": ("polyhaven:wood_floor_deck", 1.8, 0.85, (0.50, 0.34, 0.18), 0.6, 0.0),
}
# Drawn here: name -> metres one copy covers.
DRAWN = {
    "large_porcelain_tile": 2.4,
    "polished_concrete": 2.0,
    "matte_black_metal": 0.5,
    "brushed_brass": 0.5,
    "brushed_stainless": 0.5,
    "galvanized_steel": 0.5,
    "clear_glass": 1.0,
    "frosted_glass": 1.0,
    "subway_tile": 0.6,
    "butcher_block": 0.6,
    "painted_lap_siding": 1.2,
    "painted_board_and_batten": 1.2,
}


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
    if path.stem.endswith("_normal"):
        # Normal maps keep every channel at full size and are dithered, so
        # a nearly flat, glossy floor shows no blocks or steps in its shine.
        dither = np.random.default_rng(1).uniform(-0.5, 0.5, values.shape) / 255.0
        pixels = np.clip((values + dither) * 255.0 + 0.5, 0, 255).astype(np.uint8)
        Image.fromarray(pixels, "RGB").save(path, quality=95, subsampling=0)
        return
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


# Boards laid in rows: name -> (row pitch in pixels, first row's top, what
# shows the joints). Each board is found and given its own tone.
PLANKS = {
    "light_oak_planks": (128.0, 66.5, "ao"),
    "dark_walnut_planks": (32.0, -1.0, "height"),
    "deck_boards": (SIZE / 12, 4.0, "ao"),
    "new_deck_boards": (SIZE / 12, 4.0, "ao"),
}


def boards(edge: np.ndarray, pitch: float, top: float) -> np.ndarray:
    """A number for each board: rows `pitch` pixels apart, cut where
    `edge` (strongest along an end joint) peaks across a row."""
    rows = int(round(SIZE / pitch))
    ys = np.arange(SIZE)
    row = np.floor((ys - top) / pitch).astype(int) % rows
    inside = (ys - top) % pitch
    ids = np.zeros((SIZE, SIZE), np.int64)
    for r in range(rows):
        band = ys[(row == r) & (np.minimum(inside, pitch - inside) > max(3.0, pitch * 0.15))]
        profile = edge[band].mean(axis=0)
        threshold = profile.mean() + 4 * profile.std()
        peaks = [x for x in range(SIZE)
                 if profile[x] > threshold and profile[x] == profile[np.arange(x - 8, x + 9) % SIZE].max()]
        cut = np.searchsorted(np.array(peaks, dtype=np.int64), np.arange(SIZE), side="right")
        if peaks:
            cut[cut == len(peaks)] = 0  # the last board runs round into the first
        ids[row == r] = r * 1000 + cut[None, :]
    return ids


def seams(ids: np.ndarray) -> np.ndarray:
    """0 on the line between two boards, 1 a couple of pixels away."""
    cut = np.zeros(ids.shape, np.float32)
    for axis in (0, 1):
        step = (ids != np.roll(ids, 1, axis=axis)).astype(np.float32)
        cut = np.maximum(cut, np.maximum(step, np.roll(step, -1, axis=axis)))
    soft = np.maximum(cut, 0.5 * broad(cut, 3.0) / max(broad(cut, 3.0).max(), 1e-6))
    return 1.0 - np.clip(soft, 0.0, 1.0)


def toned(name: str, color, normal, ao, rough, raw_ao, raw_height):
    """Each board a little lighter or darker and warmer or cooler, with a
    clear joint between them."""
    pitch, top, shows = PLANKS[name]
    if shows == "ao":
        edge = 1.0 - raw_ao
    else:
        edge = np.abs(np.roll(raw_height, -1, axis=1) - np.roll(raw_height, 1, axis=1))
    ids = boards(edge, pitch, top)
    rng = np.random.default_rng(11)
    # Deck boards run the whole porch: one tone down each, a gentle one,
    # so from a few metres off they read as long boards, not patches.
    long = name in DECKS
    by = (ids // 1000) * 1000 if long else ids
    spread = 0.07 if long else 0.16
    tones = {k: (rng.uniform(1 - spread, 1 + spread), rng.uniform(-0.04, 0.04)) for k in np.unique(by)}
    light = np.vectorize(lambda k: tones[k][0], otypes=[np.float32])(by)
    warm = np.vectorize(lambda k: tones[k][1], otypes=[np.float32])(by)
    color = color * light[..., None] * (1 + warm[..., None] * np.array([1.0, 0.0, -1.0]))
    joint = seams(ids)
    if long:
        # The wood's own knots and streaks softened, and a gap about 6 mm
        # wide between two boards, dark all along, so the boards show as
        # long lines from a distance.
        mean = color.reshape(-1, 3).mean(axis=0)
        color = mean + 0.6 * (color - mean)
        gap = seams((ids // 1000) * 1000)
        gap = np.minimum(gap, np.minimum(np.roll(gap, 1, axis=0), np.roll(gap, -1, axis=0)))
        joint = np.minimum(joint, gap)
        color = color * (0.12 + 0.88 * gap)[..., None]
    color = color * (0.35 + 0.65 * joint)[..., None]
    normal = combined(normal, normals_of(joint, 3.0))
    ao = ao * (0.55 + 0.45 * joint)
    rough = np.maximum(rough, (1 - joint) * 0.9)
    return color, normal, ao, rough


def slabs(maps: list, count: int, seed: int) -> list:
    """Each of `count` x `count` slabs cut from its own place in the stone,
    so its veins don't run on into the next slab's."""
    rng = np.random.default_rng(seed)
    side = SIZE // count
    out = [m.copy() for m in maps]
    for i in range(count):
        for j in range(count):
            dy, dx = (int(v) for v in rng.integers(0, SIZE, 2))
            shade = rng.uniform(0.94, 1.06)
            for k, m in enumerate(maps):
                part = np.roll(m, (dy, dx), axis=(0, 1))[i * side:(i + 1) * side, j * side:(j + 1) * side]
                out[k][i * side:(i + 1) * side, j * side:(j + 1) * side] = part * shade if k == 0 else part
    return out


# The decking sets: weathered boards and the same boards new.
DECKS = ("deck_boards", "new_deck_boards")


def photo(name: str, folder: Path, out: Path) -> None:
    source, metres, flatten, target, rough_mean, metal = PHOTOS[name]
    sid = set_id(source)
    color = evened(read(find(folder, sid, "Color")), flatten, target)
    normal = read(find(folder, sid, "NormalGL"))
    rough = read(find(folder, sid, "Roughness"), "L")
    ao_path = find(folder, sid, "AmbientOcclusion")
    ao = read(ao_path, "L") if ao_path else np.ones((SIZE, SIZE), np.float32)
    if name in DECKS:
        # Each board slid along itself by its own amount, so its knots
        # don't line up with the next board's.
        pitch, top, _ = PLANKS[name]
        rng = np.random.default_rng(17)
        band = (np.floor((np.arange(SIZE) - top) / pitch).astype(int)) % 12
        shift = rng.integers(0, SIZE, 12)
        maps = [color, normal, rough, ao]
        for k in range(12):
            rows = band == k
            for m in maps:
                m[rows] = np.roll(m[rows], shift[k], axis=1)
        color, normal, rough, ao = maps
    if name in PLANKS:
        raw_height = read(find(folder, sid, "Displacement"), "L") if find(folder, sid, "Displacement") else ao
        color, normal, ao, rough = toned(name, color, normal, ao, rough, ao, raw_height)
    if name == "travertine_slab":
        # Honed 0.6 m slabs (two each way over a copy) with fine grout,
        # each cut from its own part of the stone.
        color, normal, rough, ao = slabs([color, normal, rough, ao], 2, 7)
        height = joints(2, SIZE / metres * 0.003)
        grout = height[..., None]
        color = color * (0.55 + 0.45 * grout) + np.array([0.30, 0.27, 0.22]) * 0.45 * (1 - grout)
        normal = combined(normal, normals_of(height, 4.0))
        ao = ao * (0.6 + 0.4 * height)
        rough = np.maximum(rough, 1 - height)
    if name == "garage_epoxy":
        # A flat epoxy coat over a slab, fine chips a few millimetres
        # across of light and dark grey all through it.
        mean = color.reshape(-1, 3).mean(axis=0)
        color = mean + 0.25 * (color - mean)
        rng = np.random.default_rng(3)
        flakes = np.zeros((SIZE, SIZE, 3), np.float32)
        mask = np.zeros((SIZE, SIZE), np.float32)
        base = float(mean @ LUMA)
        for _ in range(60000):
            y, x = rng.integers(0, SIZE, 2)
            h, w = (int(v) for v in rng.integers(1, 3, 2))
            shade = base * rng.choice([1.6, 1.3, 0.7, 0.45]) * np.array([1.0, 1.0, 1.02])
            ys, xs = np.arange(y, y + h) % SIZE, np.arange(x, x + w) % SIZE
            flakes[np.ix_(ys, xs)] = shade
            mask[np.ix_(ys, xs)] = 1.0
        color = color * (1 - mask[..., None]) + flakes * mask[..., None]
        # The coat levels the slab's bumps out almost entirely.
        n = normal * 2 - 1
        n[..., 0:2] *= 0.06
        normal = (n / np.linalg.norm(n, axis=-1, keepdims=True) + 1) / 2
        rough = 0.5 + 0.05 * (rough - rough.mean())
        ao = 0.9 + 0.1 * ao
    if name == "painted_satin_wood":
        # Paint fills the grain: only a faint trace of it shows through.
        n = normal * 2 - 1
        n[..., 0:2] *= 0.3
        normal = (n / np.linalg.norm(n, axis=-1, keepdims=True) + 1) / 2
        ao = 0.85 + 0.15 * ao
        mean = color.reshape(-1, 3).mean(axis=0)
        color = mean + 0.12 * (color - mean)
    if name == "soapstone":
        # Soapstone is grey-green rather than black: lifted a little and
        # cooled, its pale veins kept.
        lum = color @ LUMA
        color = (0.6 * lum + 0.012)[..., None] * np.array([0.95, 1.0, 0.98])
    if name == "formed_concrete":
        # The panel lines, tie holes and pits darker in the colour, so
        # they show from a few metres off, as on a real cast wall.
        color = color * np.clip(1.0 - 2.2 * (0.985 - ao), 0.4, 1.0)[..., None]
    if name in ("poured_concrete", "formed_concrete"):
        # A formed wall is flat: the photo's deep occlusion only darkens
        # it, and in shade a dark grey reads blue under the sky.
        ao = 0.85 + 0.15 * ao
    if name == "bluestone_flagstone":
        # Grey mortar between the blue-grey stones, not the photo's brown.
        lum = color @ LUMA
        warm = np.clip((color[..., 0] - color[..., 2]) / np.maximum(lum, 1e-4) * 4.0, 0.0, 1.0)
        grey = (1.15 * lum)[..., None] * np.array([1.0, 1.0, 0.98])
        color = color * (1 - warm[..., None]) + grey * warm[..., None]
    if name == "stamped_concrete":
        # One colour poured, its joints a shade of their own: the
        # stones' own shades mostly taken out.
        mean = color.reshape(-1, 3).mean(axis=0)
        color = (mean + 0.25 * (color - mean)) * (0.55 + 0.45 * ao ** 2)[..., None]
        # Pressed into the slab, not laid: shallower than real stone.
        n = normal * 2 - 1
        n[..., 0:2] *= 0.6
        normal = (n / np.linalg.norm(n, axis=-1, keepdims=True) + 1) / 2
    if name in ("painted_satin_wood", "dark_walnut", *DECKS):
        # Its grain runs across the photo: turned to run up like the rest.
        color, rough, ao = (np.rot90(m) for m in (color, rough, ao))
        n = np.rot90(normal) * 2 - 1
        normal = (np.stack([-n[..., 1], n[..., 0], n[..., 2]], axis=-1) + 1) / 2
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
    rough = 0.45 + 0.05 * mottle
    rough = np.where(height < 0.5, 0.9, rough)
    save(packed(rough, 0.47, 0.55 + 0.45 * height, 0.0), out / "large_porcelain_tile_rough_ao.jpg")


def polished_concrete(out: Path) -> None:
    """A ground and sealed slab: soft grey clouds, the cut aggregate
    showing faintly as small stones a little lighter or darker than the
    paste, ground flat, with a satin shine."""
    rng = np.random.default_rng(9)
    metres = DRAWN["polished_concrete"]
    clouds = 0.6 * noise(rng, 160.0) + 0.3 * noise(rng, 30.0) + 0.1 * noise(rng, 4.0)
    base = np.array([0.36, 0.355, 0.345], dtype=np.float32)
    color = base * (1 + 0.12 * clouds)[..., None]
    px = SIZE / metres
    for _ in range(3800):
        y, x = rng.uniform(0, SIZE, 2)
        r = px * rng.uniform(0.002, 0.008)
        shade = rng.choice([1.12, 0.9, 1.05, 0.82]) * rng.uniform(0.97, 1.03)
        tint = np.array([1.0, 0.99, 0.97]) if rng.uniform() < 0.6 else np.array([0.98, 0.99, 1.0])
        lo, hi = int(np.floor(y - r)), int(np.ceil(y + r)) + 1
        le, ri = int(np.floor(x - r)), int(np.ceil(x + r)) + 1
        ys, xs = np.arange(lo, hi), np.arange(le, ri)
        d = np.hypot(ys[:, None] - y, xs[None, :] - x) / r
        stone = np.clip((1.0 - d) * 3.0, 0, 1)
        block = np.ix_(ys % SIZE, xs % SIZE)
        color[block] = color[block] * (1 - stone[..., None]) + (base * shade * tint) * stone[..., None]
    save(to_srgb(color), out / "polished_concrete_color.jpg")
    save(normals_of(0.004 * clouds, 2.0), out / "polished_concrete_normal.jpg")
    rough = 0.16 + 0.04 * clouds
    save(packed(rough, 0.16, np.full_like(rough, 1.0), 0.0), out / "polished_concrete_rough_ao.jpg")


def brushed(name: str, color, rough_mean: float, seed: int, out: Path) -> None:
    """Brushed metal: fine scratches all one way (up the map, as wood's
    grain), a soft satin sheen."""
    rng = np.random.default_rng(seed)
    rows = rng.standard_normal(SIZE).astype(np.float32)
    rows = np.real(np.fft.ifft(np.fft.fft(rows) * np.exp(-((np.fft.fftfreq(SIZE) * 3.0) ** 2))))
    streaks = rows[:, None] * (1 + 0.3 * noise(rng, 200.0))
    streaks += 0.4 * np.real(np.fft.ifft(np.fft.fft(rng.standard_normal((SIZE, SIZE)), axis=1)
                                       * np.exp(-((np.fft.fftfreq(SIZE) * 60.0) ** 2))[None, :], axis=1))
    streaks /= max(np.abs(streaks).max(), 1e-6)
    streaks = np.ascontiguousarray(streaks.T)
    tone = np.array(color, dtype=np.float32) * (1 + 0.05 * streaks + 0.03 * noise(rng, 300.0))[..., None]
    save(to_srgb(tone), out / f"{name}_color.jpg")
    save(normals_of(0.15 * streaks, 1.0), out / f"{name}_normal.jpg")
    rough = rough_mean + 0.06 * streaks
    save(packed(rough, rough_mean, np.ones_like(rough), 1.0), out / f"{name}_rough_ao.jpg")


def galvanized_steel(out: Path) -> None:
    """Hot-dip galvanized steel, weathered: dull light grey zinc in spangles a
    centimetre or two across, each a little lighter or darker and
    shinier or duller than the next, as on grating and stair channels."""
    rng = np.random.default_rng(29)
    # Spangles: the nearest of scattered seeds, about 1.5 cm apart over
    # the 0.5 m map, wrapping round so the map tiles.
    count = 1100
    seeds = rng.uniform(0, SIZE, (count, 2)).astype(np.float32)
    shade = rng.uniform(-1, 1, count).astype(np.float32)
    ys, xs = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    best = np.full((SIZE, SIZE), np.inf, np.float32)
    cell = np.zeros((SIZE, SIZE), np.int32)
    for k, (sy, sx) in enumerate(seeds):
        dy = np.abs(ys - sy)
        dx = np.abs(xs - sx)
        d = np.minimum(dy, SIZE - dy) ** 2 + np.minimum(dx, SIZE - dx) ** 2
        nearer = d < best
        best[nearer] = d[nearer]
        cell[nearer] = k
    spangle = shade[cell]
    mottle = noise(rng, 160.0)
    # Neutral grey: any blue on it comes from the sky it reflects, and
    # weathered zinc is dull, mostly scattering light rather than
    # mirroring it, so it's only partly metal.
    color = np.array([0.58, 0.58, 0.575], np.float32) * (1 + 0.05 * spangle + 0.04 * mottle)[..., None]
    save(to_srgb(color), out / "galvanized_steel_color.jpg")
    edges = (cell != np.roll(cell, 1, axis=0)) | (cell != np.roll(cell, 1, axis=1))
    save(normals_of(0.003 * edges.astype(np.float32) + 0.004 * noise(rng, 3.0), 2.0), out / "galvanized_steel_normal.jpg")
    rough = 0.7 + 0.08 * spangle + 0.03 * mottle
    save(packed(rough, 0.7, np.ones_like(rough), 0.35), out / "galvanized_steel_rough_ao.jpg")


def matte_black_metal(out: Path) -> None:
    """Black powder-coated steel: a faint orange-peel bumpiness, matte."""
    rng = np.random.default_rng(13)
    peel = 0.7 * noise(rng, 6.0) + 0.3 * noise(rng, 2.0)
    color = np.full((SIZE, SIZE, 3), 0.025, np.float32) * (1 + 0.08 * noise(rng, 120.0))[..., None]
    save(to_srgb(color), out / "matte_black_metal_color.jpg")
    save(normals_of(0.01 * peel, 2.0), out / "matte_black_metal_normal.jpg")
    rough = 0.62 + 0.04 * peel
    save(packed(rough, 0.62, np.ones_like(rough), 0.0), out / "matte_black_metal_rough_ao.jpg")


def glass(name: str, frosted: bool, out: Path) -> None:
    """Architectural glass, nearly white so a tint colours it: clear and
    smooth, or frosted (acid-etched) with a fine even grain."""
    rng = np.random.default_rng(17)
    grain = noise(rng, 1.5) if frosted else np.zeros((SIZE, SIZE), np.float32)
    color = np.full((SIZE, SIZE, 3), 0.90, np.float32) * np.array([0.97, 1.0, 0.99])
    save(to_srgb(color), out / f"{name}_color.jpg")
    save(normals_of(0.02 * grain, 1.0), out / f"{name}_normal.jpg")
    rough = (0.45 + 0.03 * grain) if frosted else np.full((SIZE, SIZE), 0.03, np.float32)
    save(packed(rough, 0.45 if frosted else 0.03, np.ones((SIZE, SIZE), np.float32), 0.0), out / f"{name}_rough_ao.jpg")


def subway_tile(out: Path) -> None:
    """Glossy white 75 x 150 mm wall tiles in running bond (each row moved
    half a tile), a soft bevel round each, 2 mm pale grout, each tile its
    own faint shade and a gentle wave in its glaze."""
    rng = np.random.default_rng(31)
    across, rows = 4, 8
    px_m = SIZE / DRAWN["subway_tile"]
    y = (np.arange(SIZE, dtype=np.float32) + 0.5)[:, None] * rows / SIZE
    x = (np.arange(SIZE, dtype=np.float32) + 0.5)[None, :] * across / SIZE
    row = np.floor(y).astype(int) % rows
    x = x + 0.5 * (row % 2)
    col = np.floor(x).astype(int) % across
    # Pixels to the nearest joint, up and across.
    edge_y = np.abs(y - np.round(y)) * SIZE / rows
    edge_x = np.abs(x - np.round(x)) * SIZE / across
    edge = np.minimum(edge_y + 0 * x, edge_x + 0 * y)
    joint, bevel = px_m * 0.002, px_m * 0.004
    height = np.sin(np.clip((edge - joint / 2) / bevel, 0.0, 1.0) * np.pi / 2)
    shades = rng.uniform(0.975, 1.02, (rows, across))
    shade = shades[row, col]
    wave = noise(rng, 90.0)
    base = np.array([0.86, 0.86, 0.84], dtype=np.float32)
    grout = np.array([0.62, 0.61, 0.58], dtype=np.float32)
    tile = base * shade[..., None]
    face = height[..., None]
    color = tile * face + grout * (1 - face)
    save(to_srgb(color), out / "subway_tile_color.jpg")
    save(normals_of(height + 0.01 * wave, 3.0), out / "subway_tile_normal.jpg")
    rough = np.where(height < 0.5, 0.85, 0.07 + 0.02 * wave)
    save(packed(rough, 0.12, 0.6 + 0.4 * height, 0.0), out / "subway_tile_rough_ao.jpg")


def butcher_block(folder: Path, out: Path) -> None:
    """Oiled maple strips 35 to 45 mm wide glued edge to edge, their grain
    up the map: each strip cut from its own part of Poly Haven's
    white_maple_veneer, a little lighter or darker than the next, with a
    fine glue line between them and an end joint at its own height, so the
    joints are staggered."""
    rng = np.random.default_rng(41)
    sid = "white_maple_veneer"
    # Its grain runs across the photo: turned to run up.
    color = np.rot90(evened(read(find(folder, sid, "Color")), 0.6, (0.60, 0.38, 0.18)))
    rough = np.rot90(read(find(folder, sid, "Roughness"), "L"))
    n = np.rot90(read(find(folder, sid, "NormalGL"))) * 2 - 1
    normal = (np.stack([-n[..., 1], n[..., 0], n[..., 2]], axis=-1) + 1) / 2
    # The photo covers 1 m, a copy here 0.6 m: blown up to match.
    big = int(round(SIZE / DRAWN["butcher_block"]))
    grow = lambda m: np.asarray(
        Image.fromarray(m.astype(np.float32)).resize((big, big), Image.BICUBIC)
        if m.ndim == 2
        else np.stack([np.asarray(Image.fromarray(m[..., k].astype(np.float32)).resize((big, big), Image.BICUBIC)) for k in range(3)], axis=-1),
        dtype=np.float32,
    )
    color, rough, normal = grow(np.ascontiguousarray(color)), grow(np.ascontiguousarray(rough)), grow(np.ascontiguousarray(normal))
    px_mm = SIZE / (DRAWN["butcher_block"] * 1000.0)
    # Strip widths that fill the map exactly, so it repeats seamlessly.
    widths = []
    while sum(widths) < SIZE:
        widths.append(int(round(rng.uniform(35.0, 45.0) * px_mm)))
    widths[-1] -= sum(widths) - SIZE
    if widths[-1] < 30 * px_mm:
        last = widths.pop()
        widths[-1] += last
    out_color = np.zeros((SIZE, SIZE, 3), np.float32)
    out_normal = np.zeros((SIZE, SIZE, 3), np.float32)
    out_rough = np.zeros((SIZE, SIZE), np.float32)
    height = np.ones((SIZE, SIZE), np.float32)
    y = np.arange(SIZE)
    x0 = 0
    for w in widths:
        joint = int(rng.integers(0, SIZE))
        ox, oy = int(rng.integers(0, big - w)), int(rng.integers(0, big - SIZE))
        rows = (y - joint) % SIZE + oy
        cols = np.arange(w) + ox
        tone = rng.uniform(0.86, 1.14) * np.array([1.0, 1.0, 1.0]) + rng.uniform(-0.03, 0.03) * np.array([1.0, 0.0, -1.0])
        out_color[:, x0:x0 + w] = color[rows][:, cols] * tone
        out_normal[:, x0:x0 + w] = normal[rows][:, cols]
        out_rough[:, x0:x0 + w] = rough[rows][:, cols]
        # A fine glue line down each edge, an end joint across it.
        height[:, x0] = 0.0
        height[joint, x0:x0 + w] = 0.0
        x0 += w
    height = np.minimum(height, np.roll(height, 1, axis=1))
    line = 1.0 - (1.0 - height) * 0.35
    out_color *= line[..., None]
    groove = normals_of(broad(height, 2.0), 1.5)
    save(to_srgb(out_color), out / "butcher_block_color.jpg")
    save(combined(out_normal, groove), out / "butcher_block_normal.jpg")
    ao = 0.75 + 0.25 * height
    save(packed(out_rough, 0.45, ao, 0.0), out / "butcher_block_rough_ao.jpg")


def painted_siding(name: str, out: Path, upright: bool) -> None:
    """White painted siding, 1.2 m a copy, its faint grain taken from the
    painted wood's maps: lap siding (`upright` False), eight 150 mm courses
    each lapping over the one below with a shadow under its edge, its
    grain along it; or board and batten, three 400 mm boards up the wall
    with a 64 mm batten over each joint, their grain up."""
    rng = np.random.default_rng(51 if upright else 53)
    px_m = SIZE / DRAWN[name]
    paint = read(out / "painted_satin_wood_color.jpg")
    grain = read(out / "painted_satin_wood_normal.jpg")
    if not upright:
        grain = np.rot90(grain) * 2 - 1
        grain = (np.stack([-grain[..., 1], grain[..., 0], grain[..., 2]], axis=-1) + 1) / 2
        paint = np.rot90(paint)
    base = to_linear(paint)
    pos = np.arange(SIZE, dtype=np.float32) + 0.5
    if upright:
        batten, ease = 0.064 * px_m, 0.004 * px_m
        across = pos * 3 / SIZE
        edge = np.abs(across - np.round(across)) * SIZE / 3  # pixels to a joint
        one = np.clip((batten / 2 - edge) / ease, 0.0, 1.0)
        height = np.sin(one * np.pi / 2)[None, :] * np.ones((SIZE, 1), np.float32)
        thick = 0.019 * px_m
        # A batten casts a soft shade on the boards beside it.
        near = np.clip((edge - batten / 2) / (0.02 * px_m), 0.0, 1.0)[None, :]
        ao = (0.8 + 0.2 * near) * np.ones((SIZE, 1), np.float32)
        ao = np.maximum(ao, height)
        # Each batten its own grain, slid up the wall.
        battens = np.round(across).astype(int) % 3
        for k in range(3):
            cols = (battens == k) & (height[0] > 0)
            grain[:, cols] = np.roll(grain[:, cols], int(rng.integers(0, SIZE)), axis=0)
    else:
        courses = 8
        t = (pos * courses / SIZE) % 1.0  # 0 at a course's top, 1 at its edge
        lip = 0.003 * px_m / (SIZE / courses)
        face = 0.25 + 0.75 * t
        face = np.where(t > 1 - lip, 1.0 - (t - (1 - lip)) / lip * 0.2, face)
        height = face[:, None] * np.ones((1, SIZE), np.float32)
        thick = 0.012 * px_m
        # The shadow under each course's edge, fading down the next.
        ao = (0.62 + 0.38 * np.clip(t / 0.18, 0.0, 1.0))[:, None] * np.ones((1, SIZE), np.float32)
        # Each course its own grain, slid along it.
        course = np.floor(pos * courses / SIZE).astype(int)
        for k in range(courses):
            rows = course == k
            grain[rows] = np.roll(grain[rows], int(rng.integers(0, SIZE)), axis=1)
    shade = noise(rng, 200.0)
    color = base * (1.0 + 0.015 * shade)[..., None] * (0.55 + 0.45 * ao)[..., None]
    save(to_srgb(color), out / f"{name}_color.jpg")
    save(combined(grain, normals_of(broad(height, 2.0) * thick, 1.0)), out / f"{name}_normal.jpg")
    rough = 0.5 + 0.04 * shade
    save(packed(rough, 0.5, ao, 0.0), out / f"{name}_rough_ao.jpg")


def main() -> None:
    args = sys.argv[1:]
    if args[:1] == ["--fetch"]:
        folder = Path(args[1])
        fetch(folder)
    else:
        folder = Path(args[0])
    out = Path(__file__).resolve().parent
    if "--only" in args:
        # Just these, leaving every other map as it is.
        for name in args[args.index("--only") + 1].split(","):
            if name == "galvanized_steel":
                galvanized_steel(out)
            else:
                photo(name, folder, out)
            print(name)
        return
    for name in PHOTOS:
        photo(name, folder, out)
        print(name)
    large_porcelain_tile(out)
    print("large_porcelain_tile")
    polished_concrete(out)
    print("polished_concrete")
    matte_black_metal(out)
    brushed("brushed_brass", (0.80, 0.62, 0.34), 0.32, 21, out)
    brushed("brushed_stainless", (0.55, 0.56, 0.57), 0.3, 23, out)
    galvanized_steel(out)
    glass("clear_glass", False, out)
    glass("frosted_glass", True, out)
    print("trim and doors")
    subway_tile(out)
    print("subway_tile")
    butcher_block(folder, out)
    print("butcher_block")
    painted_siding("painted_lap_siding", out, False)
    painted_siding("painted_board_and_batten", out, True)
    print("siding")


if __name__ == "__main__":
    main()
