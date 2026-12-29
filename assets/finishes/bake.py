#!/usr/bin/env python3
"""Makes the floor plan's wall finishes (the sixteen looks of Paul's two
reference sheets, eight outside and eight inside, and six more outside ones
from the building gap list). Most are baked from ambientCG's CC0 photo sets
(see README.md); the rest are drawn here (the wallpapers, shingles, subway
tile, wainscot panels, ledgestone, concrete block, the limewash and the
concrete's form joints and tie holes), so they're CC0 too.

For each finish it writes three 1024 x 1024 JPEGs:

  <name>_color.jpg     the finish as it looks (sRGB); a part's Color tints it,
                       so white leaves it as pictured
  <name>_normal.jpg    the OpenGL normal map
  <name>_rough_ao.jpg  roughness in red, ambient occlusion in green, and
                       metalness in blue (linear)

One copy of a map covers a part's TileSize: 8 units, 2.8 m. Each set is
repeated inside it a whole number of times (COPIES) so bricks, boards and
tiles come out about their real size, and the map still repeats seamlessly.

    python3 -I assets/finishes/bake.py --fetch <empty download folder> [names]

With names (`ashlar`, `ledgestone`, ...: a PHOTOS or DRAWN name) only
those are made, so the others' files are left byte for byte.

The download folder holds each ambientCG set's 1K or 2K JPEG zip, unpacked
into a folder of its id; with --fetch it downloads them there first. After
a change, rerun `python3 scripts/asset-credits.py`.
"""

import io
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

SIZE = 1024
# Metres one copy of a map covers (8 units at 0.35 m a unit).
TILE_METRES = 2.8
AGENT = {"User-Agent": "axcenity-finish-bake/1.0"}

# Our name -> (ambientCG set, copies across one map, turned a quarter turn,
# how much of its broad light and dark patches to take out, the colour it's
# brought to (linear RGB, or None to keep the photo's own), its average
# roughness).
PHOTOS = {
    "lap_siding": ("WoodSiding009", 2, False, 0.9, (0.80, 0.80, 0.78), 0.7),
    "board_and_batten": ("WoodSiding005", 1, True, 0.8, None, 0.75),
    "fieldstone": ("Bricks102", 1, False, 0.7, None, 0.9),
    "stucco": ("Plaster003", 2, False, 0.9, (0.78, 0.72, 0.60), 0.92),
    "concrete": ("Concrete017", 1, False, 0.9, (0.50, 0.50, 0.48), 0.8),
    "metal_cladding": ("CorrugatedSteel007A", 2, False, 0.95, (0.06, 0.065, 0.065), 0.45),
    "drywall": ("PaintedPlaster017", 1, False, 0.95, (0.82, 0.78, 0.70), 0.9),
    "old_brick": ("Bricks090", 3, False, 0.7, None, 0.9),
    "wood_paneling": ("WoodFloor040", 3, False, 0.8, None, 0.6),
    "venetian_plaster": ("Plaster005", 1, False, 0.6, (0.42, 0.34, 0.26), 0.35),
    # Outside wall types, batch 1 (the building gap list, 2026-12-25).
    "ashlar": ("Bricks038", 1, False, 0.7, None, 0.85),
    "painted_brick": ("Bricks060", 2, False, 0.8, (0.80, 0.79, 0.76), 0.8),
    "adobe": ("Plaster006", 1, False, 0.9, (0.30, 0.21, 0.13), 0.95),
}
# Sets only drawn from (their colour picked over for a drawn finish's
# faces), not baked as finishes of their own: id -> size.
SOURCES = {"Rock030": "1K", "Wood026": "1K", "Wood048": "1K", "Wood063": "1K", "Plaster003": "1K", "Bricks101": "2K"}
# Sets that need their 2K maps (one copy across a map).
TWO_K = {set_id for set_id, copies, *_ in PHOTOS.values() if copies == 1}
# Metal finishes: their metalness.
METAL = {"metal_cladding": 0.9}
# Finishes whose photo's normal map is softened: how much of its tilt kept.
SOFTER: dict = {}


# Sets cut up for drawn finishes (fetched as SOURCES): the bricks' faces.
CUT_FROM = {"brick": "Bricks101"}


def fetch(folder: Path) -> None:
    sizes = {set_id: "2K" if set_id in TWO_K else "1K" for set_id, *_ in PHOTOS.values()}
    for set_id, size in {**sizes, **SOURCES}.items():
        target = folder / set_id
        if target.exists():
            continue
        url = f"https://ambientcg.com/get?file={set_id}_{size}-JPG.zip"
        data = urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()
        target.mkdir(parents=True)
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            for member in archive.namelist():
                # Only the maps, flat in the set's folder.
                if member.endswith(".jpg") and "/" not in member:
                    (target / member).write_bytes(archive.read(member))


def find(folder: Path, set_id: str, kind: str) -> Path | None:
    found = sorted((folder / set_id).glob(f"{set_id}_*_{kind}.jpg"))
    return found[0] if found else None


def tiled(path: Path, copies: int, turn: bool, mode: str = "RGB") -> np.ndarray:
    """The map at `path` as floats 0 to 1, `copies` times across each way."""
    image = Image.open(path).convert(mode)
    one = SIZE // copies
    image = image.resize((one, one), Image.LANCZOS)
    values = np.asarray(image, dtype=np.float32) / 255.0
    if turn:
        values = np.rot90(values)
    reps = (copies, copies, 1) if values.ndim == 3 else (copies, copies)
    values = np.tile(values, reps)
    if values.shape[0] != SIZE:
        # A whole number of copies a little short of SIZE (3 x 341):
        # stretched to it, so it still repeats seamlessly.
        image = Image.fromarray(np.clip(values * 255.0 + 0.5, 0, 255).astype(np.uint8))
        values = np.asarray(image.resize((SIZE, SIZE), Image.LANCZOS), dtype=np.float32) / 255.0
    return values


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


def evened(color: np.ndarray, copies: int, flatten: float, target) -> np.ndarray:
    """The photo (sRGB) with its broad patches taken out, as linear RGB;
    brought to `target`'s colour if given, keeping its pattern."""
    linear = to_linear(color)
    lum = linear @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    patches = np.maximum(broad(lum, SIZE / copies), 1e-4)
    scale = (lum.mean() / patches) ** flatten
    linear = linear * scale[..., None]
    if target is None:
        return linear
    lum = (linear @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32))
    relative = lum / max(lum.mean(), 1e-4)
    return relative[..., None] * np.array(target, dtype=np.float32)


def turned_normals(normal: np.ndarray) -> np.ndarray:
    """An OpenGL normal map turned a quarter turn anticlockwise (as
    np.rot90 turns the picture): its vectors turn with it."""
    x, y = normal[..., 0] * 2 - 1, normal[..., 1] * 2 - 1
    out = normal.copy()
    out[..., 0] = (-y + 1) / 2
    out[..., 1] = (x + 1) / 2
    return out


def save(values: np.ndarray, path: Path, mode: str = "RGB") -> None:
    """Writes `values` (row 0 the top)."""
    pixels = np.clip(values * 255.0 + 0.5, 0, 255).astype(np.uint8)
    Image.fromarray(pixels, mode).save(path, quality=92)


def load(path: Path) -> np.ndarray:
    """A map `save` wrote, from 0 to 1."""
    return np.asarray(Image.open(path), np.float32) / 255.0


def packed(rough: np.ndarray, mean: float, ao: np.ndarray, metal: float) -> np.ndarray:
    """Roughness (varying round `mean`), occlusion and metalness, packed."""
    rough = np.clip(rough * (mean / max(rough.mean(), 1e-4)), 0.04, 1.0)
    return np.stack([rough, ao, np.full_like(rough, metal)], axis=-1)


# ----------------------------------------------------------- drawn maps


def normals_of(height: np.ndarray, strength: float) -> np.ndarray:
    """An OpenGL normal map from a height map (0 to 1, rows from the top),
    wrapping round at its edges."""
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) / 2.0
    drow = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) / 2.0
    # Green points up the picture: rows run down it.
    n = np.stack([-dx * strength, drow * strength, np.ones_like(height)], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return (n + 1.0) / 2.0


def noise(rng: np.random.Generator, width: float) -> np.ndarray:
    """Seamless smooth noise about `width` pixels across, -1 to 1."""
    values = broad(rng.standard_normal((SIZE, SIZE)).astype(np.float32), width)
    return values / max(np.abs(values).max(), 1e-6)


def per_metre(metres: float) -> float:
    return SIZE / TILE_METRES * metres


def under_butt(rows: np.ndarray) -> np.ndarray:
    """How much light reaches `rows` (picture rows down from a course's
    butt above): the overlap's shadow, darkest against the butt."""
    rows = np.maximum(rows, 0)
    near, far = per_metre(0.01), per_metre(0.04)
    return 1.0 - 0.5 * np.exp(-rows / near) - 0.12 * np.exp(-rows / far)


def lap_lines(out: Path) -> None:
    """Deepens the lap siding photo's line under each board's butt, in its
    colour and occlusion, so the courses read from across a street: 16
    courses to a copy, their feet where `relief.rs` puts them (0.47 units,
    0.1645 m, above the map's bottom, and every 0.175 m up)."""
    color = to_linear(load(out / "lap_siding_color.jpg"))
    packed_maps = load(out / "lap_siding_rough_ao.jpg")
    row = SIZE / 16
    foot = SIZE - 0.47 * 0.35 / TILE_METRES * SIZE
    rows = np.mod(np.arange(SIZE, dtype=np.float32) - foot, row)
    light = under_butt(rows)
    color *= light[:, None, None]
    packed_maps[..., 1] *= light[:, None]
    save(to_srgb(color), out / "lap_siding_color.jpg")
    save(packed_maps, out / "lap_siding_rough_ao.jpg")


def shingles(out: Path) -> None:
    """Cedar shingles in staggered courses, 0.18 m to the weather, each its
    own width and shade, their butts shadowed."""
    rng = np.random.default_rng(7)
    courses = 16  # 2.8 m / 16 = 0.175 m a course
    row = SIZE / courses
    color = np.zeros((SIZE, SIZE, 3), np.float32)
    height = np.zeros((SIZE, SIZE), np.float32)
    grain = noise(rng, 3.0)
    streaks = broad(rng.standard_normal((SIZE, SIZE)).astype(np.float32), 2.0)
    streaks = np.repeat(streaks[:1, :], SIZE, axis=0) * 0.6 + streaks * 0.4
    ys = np.arange(SIZE)
    for c in range(courses):
        top, bottom = int(round(c * row)), int(round((c + 1) * row))
        start = rng.uniform(0, SIZE)
        x = start
        # Round the map once from a random start, wrapping at its edge.
        while x < start + SIZE:
            width = min(per_metre(rng.uniform(0.09, 0.3)), start + SIZE - x)
            # Weathered cedar: grey-brown, some shingles newer and warmer.
            shade = rng.uniform(0.8, 1.12)
            warm = rng.uniform(0.0, 1.0) ** 3
            hue = (np.array([0.20, 0.17, 0.14]) * (1 - warm) + np.array([0.30, 0.19, 0.11]) * warm) * shade
            a, b = int(x), int(x + width)
            cols = np.arange(a, b) % SIZE
            # Butt at the bottom of the course, thicker there.
            t = (ys[top:bottom] - top) / max(bottom - top, 1)
            color[top:bottom][:, cols] = hue
            height[top:bottom][:, cols] = (0.3 + 0.7 * t)[:, None]
            # A dark gap between shingles.
            for gap in (cols[:2], cols[-1:]):
                color[top:bottom][:, gap] *= 0.35
                height[top:bottom][:, gap] = 0.0
            x += width
        # Shadow under the course above, deepest at its butt and fading
        # over 2 cm, so the courses still read when the map is seen small.
        color[top:bottom] *= under_butt(ys[top:bottom] - top)[:, None, None]
    color *= (1.0 + 0.1 * grain + 0.35 * streaks / max(np.abs(streaks).max(), 1e-6))[..., None]
    save(to_srgb(color), out / "wood_shingles_color.jpg")
    save(normals_of(height + 0.05 * grain, 6.0), out / "wood_shingles_normal.jpg")
    ao = np.clip(0.55 + 0.45 * height, 0, 1)
    save(packed(0.8 + 0.1 * grain, 0.85, ao, 0.0), out / "wood_shingles_rough_ao.jpg")


def subway_tile(out: Path) -> None:
    """Glossy white 3 x 6 inch tiles in running bond with thin grey grout
    and rounded edges."""
    rng = np.random.default_rng(11)
    across, rows = 18, 36  # 0.156 m x 0.078 m each, grout included
    w, h = SIZE / across, SIZE / rows
    grout = 2.2
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    row = np.floor(yy / h)
    shift = (row % 2) * w / 2
    u = np.mod(xx + shift, w)
    v = np.mod(yy, h)
    edge = np.minimum(np.minimum(u, w - u), np.minimum(v, h - v))
    # 0 in the grout, rising over the tile's rounded edge to 1.
    height = np.clip((edge - grout / 2) / 3.0, 0, 1)
    height = np.sin(height * np.pi / 2)
    tile_id = (np.floor((xx + shift) / w) % across) + row * across
    shades = rng.uniform(0.96, 1.0, across * rows + across)
    shade = shades[tile_id.astype(int) % len(shades)]
    white = np.array([0.86, 0.86, 0.84], np.float32)
    grey = np.array([0.42, 0.42, 0.40], np.float32)
    is_tile = (edge > grout / 2)[..., None]
    color = np.where(is_tile, white * shade[..., None], grey)
    save(to_srgb(color), out / "subway_tile_color.jpg")
    save(normals_of(height, 2.5), out / "subway_tile_normal.jpg")
    rough = np.where(edge > grout / 2, 0.12, 0.9).astype(np.float32)
    ao = np.clip(0.6 + 0.4 * height, 0, 1)
    save(packed(rough, 0.18, ao, 0.0), out / "subway_tile_rough_ao.jpg")


def awning_canvas(out: Path) -> None:
    """Woven acrylic awning canvas, near white so a part's Color dyes it:
    a plain weave of 1.4 mm threads, each a little lighter or darker than
    the next and slubbed along its length, with the faint streaks down
    the warp that cloth from a loom has. One copy is 0.35 m (the material
    file repeats it eight times across a part's 2.8 m `TileSize`), so the
    threads come out their size, four pixels each; the warp runs up the
    map."""
    rng = np.random.default_rng(23)
    copy = 0.35
    pitch = SIZE / (copy / 0.0014)  # pixels from thread to thread
    count = int(round(SIZE / pitch))
    pitch = SIZE / count
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    px, py = xx / pitch, yy / pitch
    ix, iy = np.floor(px).astype(int), np.floor(py).astype(int)
    fx, fy = px - ix, py - iy
    across = np.sin(np.pi * fx)  # round over a warp thread
    along = np.sin(np.pi * fy)  # round over a weft thread
    warp_over = (ix + iy) % 2 == 0
    warp = across * (0.55 + 0.45 * along)
    weft = along * (0.55 + 0.45 * across)
    height = np.where(warp_over, warp, weft).astype(np.float32)
    # Each thread its own shade, slubbed (thicker, lighter) here and there
    # along it, as spun yarn is.
    warp_shade = rng.uniform(-1.0, 1.0, count).astype(np.float32)
    weft_shade = rng.uniform(-1.0, 1.0, count).astype(np.float32)
    slubs = np.clip(noise(rng, 6.0), 0, 1) ** 3
    shade = np.where(
        warp_over,
        0.025 * warp_shade[ix % count] + 0.05 * slubs,
        0.02 * weft_shade[iy % count] + 0.03 * np.roll(slubs, SIZE // 3, axis=1),
    )
    # Faint streaks down the warp: narrow across, long along.
    streaks = broad(rng.standard_normal((SIZE, SIZE)).astype(np.float32), 1.0)
    streaks = np.mean(
        [np.roll(streaks, k * 7, axis=0) for k in range(24)], axis=0
    )
    streaks /= max(np.abs(streaks).max(), 1e-6)
    tone = 0.72 + 0.14 * height + shade + 0.02 * streaks + 0.01 * noise(rng, 90.0)
    color = np.stack([tone * 1.0, tone * 0.995, tone * 0.985], axis=-1)
    save(to_srgb(np.clip(color, 0, 1)), out / "awning_canvas_color.jpg")
    save(normals_of(height * 1.0, 1.6), out / "awning_canvas_normal.jpg")
    rough = 0.86 - 0.08 * height + 0.02 * streaks
    ao = np.clip(0.78 + 0.22 * height, 0, 1)
    save(packed(rough, 0.82, ao, 0.0), out / "awning_canvas_rough_ao.jpg")


def cathedral_glass(out: Path) -> None:
    """Rolled cathedral glass for leaded and stained lights, near white so
    a piece's colour stains it: soft streaks along the roll, waving a
    little, and broad clouding where the colour ran thicker; its surface
    gently rippled and a little wavy over all, as rolled glass is, and
    glossy. One copy is 0.7 m (the material files repeat it four times
    across a part's 2.8 m `TileSize`, `crates/editor/src/app/glass_finishes.rs`),
    so the ripples come out about 2 cm apart; the roll runs up the map."""
    rng = np.random.default_rng(41)
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    # Streaks: noise narrow across and long along, its lines bent by a
    # broad wave so they aren't ruled straight.
    sigma_x, sigma_y = 16.0 / 6.0, 320.0 / 6.0
    f = np.fft.fftfreq(SIZE)
    kernel = np.exp(-2.0 * np.pi**2 * ((sigma_y * f[:, None]) ** 2 + (sigma_x * f[None, :]) ** 2))
    raw = np.real(np.fft.ifft2(np.fft.fft2(rng.standard_normal((SIZE, SIZE))) * kernel))
    raw /= max(np.abs(raw).max(), 1e-6)
    bend = noise(rng, 300.0) * 22.0
    cols = (xx + bend).astype(int) % SIZE
    streaks = raw[yy.astype(int), cols].astype(np.float32)
    cloud = noise(rng, 170.0)
    tone = 0.9 + 0.06 * streaks + 0.06 * cloud
    color = np.stack([tone, tone, tone], axis=-1)
    # Already sRGB: the tone is what the picture shows.
    save(np.clip(color, 0, 1), out / "cathedral_glass_color.jpg")
    # Ripples about 2 cm apart, and a broad waviness under them.
    ripple = noise(rng, 36.0)
    wave = noise(rng, 260.0)
    height = 0.5 + 0.25 * ripple + 0.25 * wave
    save(normals_of(height, 6.0), out / "cathedral_glass_normal.jpg")
    rough = 0.07 + 0.02 * streaks
    ao = np.ones_like(rough)
    save(packed(rough, 0.07, ao, 0.0), out / "cathedral_glass_rough_ao.jpg")


def tileable_draw(draw_one, background, scale: int = 2) -> Image.Image:
    """A pattern drawn at `scale` times size by `draw_one(draw, dx, dy)`
    nine times (shifted a map's width and height each way), so what
    crosses an edge comes in at the other, then shrunk."""
    big = SIZE * scale
    image = Image.new("RGB", (big, big), background)
    draw = ImageDraw.Draw(image)
    for dx in (-big, 0, big):
        for dy in (-big, 0, big):
            draw_one(draw, dx, dy, scale)
    return image.resize((SIZE, SIZE), Image.LANCZOS)


def paper(out: Path, name: str, image: Image.Image, seed: int) -> None:
    """A wallpaper's maps: a faint paper grain and seams every 0.53 m."""
    rng = np.random.default_rng(seed)
    color = to_linear(np.asarray(image, np.float32) / 255.0)
    grain = noise(rng, 2.0)
    color *= (1.0 + 0.05 * grain)[..., None]
    height = 0.5 + 0.3 * grain
    # Roll seams: 0.56 m apart (5 a map), a hair darker.
    for k in range(5):
        x = int(round(k * SIZE / 5))
        color[:, x] *= 0.85
        height[:, x] -= 0.3
    save(to_srgb(color), out / f"{name}_color.jpg")
    save(normals_of(height, 1.5), out / f"{name}_normal.jpg")
    save(packed(0.8 + 0.05 * grain, 0.75, np.ones((SIZE, SIZE), np.float32), 0.0), out / f"{name}_rough_ao.jpg")


def floral_wallpaper(out: Path) -> None:
    """Vintage botanical sprays (roses, buds and leaves on curving stems)
    on cream, two to each 0.56 m repeat, in a half drop."""
    rng = np.random.default_rng(3)
    repeat = SIZE / 5
    sprays = []
    for i in range(5):
        for j in range(5):
            for half, flip in ((0.0, 1.0), (0.5, -1.0)):
                x = (i + half) * repeat + rng.uniform(-6, 6)
                y = (j + half) * repeat + rng.uniform(-6, 6)
                sprays.append((x, y, rng.uniform(-0.5, 0.5), flip, rng.integers(0, 3)))
    roses = [(190, 118, 116), (212, 152, 140), (170, 104, 112)]
    leaf, dark_leaf, stem = (128, 150, 112), (100, 124, 92), (112, 124, 92)

    def leaf_shape(cx, cy, angle, length, width):
        """A pointed leaf from (cx, cy) along `angle`."""
        d = np.array([np.cos(angle), np.sin(angle)])
        n = np.array([-d[1], d[0]])
        points = []
        for t in np.linspace(0, 1, 9):
            w = np.sin(t * np.pi) * width
            points.append((cx + d[0] * length * t + n[0] * w, cy + d[1] * length * t + n[1] * w))
        for t in np.linspace(1, 0, 9):
            w = np.sin(t * np.pi) * width
            points.append((cx + d[0] * length * t - n[0] * w, cy + d[1] * length * t - n[1] * w))
        return points

    def rose(draw, cx, cy, r, color):
        dark = tuple(int(c * 0.8) for c in color)
        light = tuple(min(255, int(c * 1.1)) for c in color)
        for k in range(7):
            a = k / 7 * 2 * np.pi
            px, py = cx + np.cos(a) * r * 0.5, cy + np.sin(a) * r * 0.5
            q = r * 0.55
            draw.ellipse([px - q, py - q, px + q, py + q], fill=color, outline=dark, width=2)
        q = r * 0.5
        draw.ellipse([cx - q, cy - q, cx + q, cy + q], fill=light, outline=dark, width=2)
        q = r * 0.22
        draw.ellipse([cx - q, cy - q, cx + q, cy + q], fill=dark)

    def draw_one(draw, dx, dy, s):
        for x, y, turn, flip, kind in sprays:
            cx, cy = x * s + dx, y * s + dy
            # A curving stem with leaves along it, a rose at its head and
            # buds on short side stems.
            stem_points = []
            for t in np.linspace(0, 1, 12):
                a = turn + flip * 0.9 * t
                stem_points.append((cx - np.sin(a) * 70 * s * (t - 0.5) * 2,
                                    cy + np.cos(a) * 70 * s * (t - 0.5) * 2))
            draw.line(stem_points, fill=stem, width=int(3 * s))
            for k, t in enumerate((0.2, 0.4, 0.62, 0.8)):
                px, py = stem_points[int(t * 11)]
                side = 1 if k % 2 else -1
                angle = turn + np.pi / 2 + side * 1.0 + flip * 0.3
                draw.polygon(leaf_shape(px, py, angle, 30 * s, 9 * s),
                             fill=leaf if k % 2 else dark_leaf)
            hx, hy = stem_points[0]
            rose(draw, hx, hy, (24 if kind else 19) * s, roses[kind])
            for t, side in ((0.5, 1), (0.9, -1)):
                px, py = stem_points[int(t * 11)]
                bx, by = px + side * 22 * s, py - 10 * s
                draw.line([(px, py), (bx, by)], fill=stem, width=int(2 * s))
                b = 7 * s
                draw.ellipse([bx - b, by - b * 1.3, bx + b, by + b * 1.3], fill=roses[2])

    image = tileable_draw(draw_one, (238, 228, 206))
    image = image.filter(ImageFilter.GaussianBlur(0.5))
    paper(out, "floral_wallpaper", image, 3)


def geometric_wallpaper(out: Path) -> None:
    """A navy ground with a gold lattice of octagons and diamonds, 0.35 m a
    repeat."""
    repeat = SIZE / 8
    navy, gold, cream = (38, 50, 78), (196, 164, 104), (214, 204, 180)

    def draw_one(draw, dx, dy, s):
        r = repeat * s
        for i in range(8):
            for j in range(8):
                cx, cy = (i + 0.5) * r + dx, (j + 0.5) * r + dy
                k = r * 0.42
                c = k * 0.42
                octagon = [
                    (cx - c, cy - k), (cx + c, cy - k), (cx + k, cy - c), (cx + k, cy + c),
                    (cx + c, cy + k), (cx - c, cy + k), (cx - k, cy + c), (cx - k, cy - c),
                ]
                draw.polygon(octagon, outline=gold, width=int(3 * s))
                # A diamond where four octagons meet, and one inside.
                for ox, oy in ((0, 0), (r / 2, r / 2)):
                    qx, qy, q = cx + ox, cy + oy, r * (0.1 if ox else 0.16)
                    draw.polygon([(qx, qy - q), (qx + q, qy), (qx, qy + q), (qx - q, qy)],
                                 outline=gold if ox else cream, width=int(2 * s))
                draw.line([(cx - r / 2, cy - r / 2), (cx - k, cy - c)], fill=gold, width=int(2 * s))

    paper(out, "geometric_wallpaper", tileable_draw(draw_one, navy), 5)


def wainscoting(out: Path) -> None:
    """White painted raised panels for the lower part of a wall, from the
    floor (the picture's bottom) up to 0.91 m (36 in), where the chair rail
    caps them (`WAINSCOT_HEIGHT` in `floor_plan/wall_sides.rs`; above it the
    wall is painted drywall). A flat base board 0.15 m tall, a bottom rail
    and a top rail, and stiles 0.56 m apart round panels taller than wide
    (about 0.48 by 0.53 m). Plain paint above the top."""
    rng = np.random.default_rng(13)
    height = np.zeros((SIZE, SIZE), np.float32)
    px = per_metre(1.0)
    top = SIZE - int(0.91 * px)  # rows from the top: the top rail's top
    base = SIZE - int(0.15 * px)  # the base board's top
    stile = 0.08 * px
    pitch = SIZE / 5
    xs = np.arange(SIZE, dtype=np.float32)
    ys = np.arange(SIZE, dtype=np.float32)
    # The frame (rails and stiles) stands at 0.6; each panel's field sinks
    # to 0.3 at its bevelled edge and rises to 0.55 in its raised middle.
    band = (ys >= top) & (ys < base)
    u = np.mod(xs, pitch)
    du = np.minimum(u - stile / 2, pitch - stile / 2 - u)
    # The top rail is deeper than the bottom one: the chair rail covers its
    # top 5.6 cm.
    dv = np.minimum(ys - (top + 0.15 * px), (base - 0.08 * px) - ys)
    inside = np.minimum(du[None, :], dv[:, None])
    field = np.where(inside < 0, 0.6, np.clip(0.3 + inside / (0.04 * px) * 0.25, 0.3, 0.55))
    height[band] = field[band]
    height[:top] = 0.6
    # The base board stands a little proud of the frame, with a groove at
    # its top.
    height[base:] = 0.7
    height[base : base + max(int(0.01 * px), 1)] = 0.45
    grain = noise(rng, 2.0)
    color = np.full((SIZE, SIZE, 3), 0.83, np.float32) * np.array([1.0, 0.99, 0.96])
    ao = np.clip(1.0 - np.maximum(0.6 - height, 0) * 1.2, 0, 1)
    color *= ao[..., None] * (1.0 + 0.02 * grain)[..., None]
    save(to_srgb(color), out / "wainscoting_color.jpg")
    save(normals_of(height + 0.003 * grain, 40.0), out / "wainscoting_normal.jpg")
    save(packed(0.6 + 0.02 * grain, 0.5, ao, 0.0), out / "wainscoting_rough_ao.jpg")


def write_units(out: Path, name: str, shapes: list) -> None:
    """Writes a drawn finish's `<name>_units.json`: each block or stone a
    convex outline, anticlockwise, in units (8 to a copy of the map) across
    and up from the map's bottom left (as `units` writes a traced one)."""
    import json

    found = [[[round(float(x), 3), round(float(y), 3)] for x, y in shape] for shape in shapes]
    (out / f"{name}_units.json").write_text(json.dumps({"tile": 8, "units": found}, separators=(",", ":")) + "\n")


def picked(source: np.ndarray, rng: np.random.Generator, shape: tuple) -> np.ndarray:
    """A piece of the (repeating) `source` map `shape` in size, from a
    random place, a random way round: one stone's or block's face."""
    h, w = shape
    sy, sx = rng.integers(0, source.shape[0]), rng.integers(0, source.shape[1])
    rows = (sy + np.arange(h)) % source.shape[0]
    cols = (sx + np.arange(w)) % source.shape[1]
    piece = source[rows][:, cols]
    if rng.uniform() < 0.5:
        piece = piece[:, ::-1]
    if rng.uniform() < 0.5:
        piece = piece[::-1]
    return piece


def inside_convex(corners: list, h: int, w: int) -> np.ndarray:
    """How far each pixel of an `h` by `w` piece is inside the convex
    outline `corners` ((x, y) in its pixels), in pixels: below 0 outside."""
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32) + 0.5
    cx = sum(x for x, _ in corners) / len(corners)
    cy = sum(y for _, y in corners) / len(corners)
    depth = np.full((h, w), np.inf, np.float32)
    for (ax, ay), (bx, by) in zip(corners, corners[1:] + corners[:1]):
        dx, dy = bx - ax, by - ay
        length = max(np.hypot(dx, dy), 1e-6)
        nx, ny = -dy / length, dx / length
        # The normal pointing in, towards the middle.
        if (cx - ax) * nx + (cy - ay) * ny < 0:
            nx, ny = -nx, -ny
        depth = np.minimum(depth, (xx - ax) * nx + (yy - ay) * ny)
    return depth


def ledgestone(folder: Path, out: Path) -> None:
    """Dry-stacked ledgestone: split stones 3.5 to 16 cm tall and 12 to 55
    cm long in rough courses, stacked almost touching with no mortar, each
    with broken corners and ragged edges, a split face in steps, and the
    grain of a rock photo (ambientCG Rock030) in warm tan, rust, buff,
    brown or grey, often streaked with a second. Writes the stones'
    outlines too (convex: their broken corners cut off), so they stand out
    where they're drawn."""
    rng = np.random.default_rng(23)
    # Only the photo's light and dark: each stone's colour is its own.
    rock = to_linear(tiled(find(folder, "Rock030", "Color"), 2, False))
    rock = rock @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    rock = (1.0 + 0.6 * (rock / max(float(rock.mean()), 1e-4) - 1.0))[..., None]
    # Courses whose heights add up to the map's: mostly thin, some thick.
    heights = []
    while sum(heights) < TILE_METRES:
        pick = rng.uniform()
        heights.append(rng.uniform(0.035, 0.075) if pick < 0.55 else rng.uniform(0.075, 0.12) if pick < 0.9 else rng.uniform(0.12, 0.16))
    heights = np.array(heights) * TILE_METRES / sum(heights)
    color = np.zeros((SIZE, SIZE, 3), np.float32)
    height = np.zeros((SIZE, SIZE), np.float32)
    covered = np.zeros((SIZE, SIZE), bool)
    gap = per_metre(0.003)
    # Linear: tan, rust, buff, brown, grey (photos of ledgestone veneer).
    hues = [np.array(c, np.float32) for c in ((0.50, 0.35, 0.18), (0.45, 0.19, 0.07), (0.56, 0.46, 0.30), (0.33, 0.21, 0.11), (0.28, 0.27, 0.23))]
    weights = np.array([0.3, 0.2, 0.2, 0.15, 0.15])
    split = noise(rng, 40.0)
    streaks = noise(rng, 25.0)
    ragged = noise(rng, 5.0)
    shapes = []
    top = 0.0
    for course in heights:
        bottom = top + per_metre(course)
        start = rng.uniform(0, SIZE)
        x = start
        while x < start + SIZE - per_metre(0.1):
            length = min(per_metre(rng.uniform(0.12, 0.55)), start + SIZE - x)
            if start + SIZE - (x + length) < per_metre(0.1):
                length = start + SIZE - x
            # This stone: a touch thinner than its course, its top and
            # bottom a little out of level, its corners broken off.
            t0 = top + gap / 2 + rng.uniform(0, 0.5) * gap
            t1 = bottom - gap / 2 - rng.uniform(0, 0.5) * gap
            x0, x1 = x + gap / 2, x + length - gap / 2
            tall = t1 - t0
            lean = rng.uniform(-0.06, 0.06) * tall
            # Each corner (bottom left, bottom right, top right, top left)
            # cut back along the stone and up its end, or left square.
            long_way = x1 - x0
            cuts = [
                (min(rng.uniform(0.03, 0.4) * tall, 0.3 * long_way), rng.uniform(0.05, 0.4) * tall)
                if rng.uniform() < 0.45
                else (0.0, 0.0)
                for _ in range(4)
            ]
            # Out of level only inwards, so it never reaches into the next
            # course.
            lo, hi = max(lean, 0.0), max(-lean, 0.0)
            box = [(x0, t1 - lo), (x1, t1 - hi), (x1, t0 + lo), (x0, t0 + hi)]
            corners = []
            for k, (cx, cy) in enumerate(box):
                if cuts[k] == (0.0, 0.0):
                    corners.append((cx, cy))
                    continue
                along = cuts[k][0] * (1 if k in (0, 3) else -1)
                up = cuts[k][1] * (-1 if k in (0, 1) else 1)
                # Going round: bottom left comes in up its end, then along.
                first, last = ((cx, cy + up), (cx + along, cy)) if k in (0, 2) else ((cx + along, cy), (cx, cy + up))
                # A break isn't a straight chamfer: a point between, pushed
                # out towards the corner it broke off (so still convex).
                t, bulge = rng.uniform(0.3, 0.7), rng.uniform(0.1, 0.45)
                mid = (first[0] + (last[0] - first[0]) * t, first[1] + (last[1] - first[1]) * t)
                mid = (mid[0] + (cx - mid[0]) * bulge, mid[1] + (cy - mid[1]) * bulge)
                corners += [first, mid, last]
            ox, oy = int(np.floor(x0)) - 2, int(np.floor(min(t0 - abs(lean), t0))) - 2
            w = int(np.ceil(x1)) - ox + 3
            h = int(np.ceil(t1 + abs(lean))) - oy + 3
            local = [(cx - ox, cy - oy) for cx, cy in corners]
            depth = inside_convex(local, h, w)
            rows = (oy + np.arange(h)) % SIZE
            cols = (ox + np.arange(w)) % SIZE
            # Ragged edges: here and there a chip broken out of the edge.
            chip = np.clip(ragged[np.ix_(rows, cols)] * 3.0 - 1.2, 0, 1)
            # The stone's colour reaches its outline, so the sides and
            # bevel the wall builds from that outline are stone, not gap.
            whole = depth > -0.5
            depth = depth - 0.2 - 2.5 * chip
            rise = np.clip(depth / per_metre(0.01), 0, 1) ** 0.7
            # A split face: the stone's own tilt and layers stepped off it.
            tilt = rng.uniform(-1, 1, 2)
            yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
            plane = 0.12 * (tilt[0] * (xx / max(w, 1) - 0.5) + tilt[1] * (yy / max(h, 1) - 0.5))
            q = (split[np.ix_(rows, cols)] + 1.0) * 1.6 + rng.uniform(0, 1)
            steps = np.floor(q) + np.clip((q - np.floor(q) - 0.8) / 0.2, 0, 1)
            face_h = 0.62 + plane + 0.09 * (steps - steps.mean())
            first, second = rng.choice(len(hues), 2, p=weights)
            mix = np.clip(0.5 + 1.5 * streaks[np.ix_(rows, cols)] + rng.uniform(-0.6, 0.6), 0, 1)
            mix = mix * rng.uniform(0.0, 0.8)
            hue = hues[first] * (1 - mix[..., None]) + hues[second] * mix[..., None]
            face = picked(rock, rng, (h, w)) * hue * rng.uniform(0.85, 1.12)
            # Steps facing up catch a little light, down a little shade.
            face = face * (0.92 + 0.16 * np.clip(steps - steps.mean(), -0.5, 0.5))[..., None] * 0.5 + face * 0.5
            for r, row in enumerate(rows):
                inside = whole[r]
                if not inside.any():
                    continue
                c = cols[inside]
                covered[row, c] = True
                color[row, c] = face[r, inside] * (0.72 + 0.28 * rise[r, inside])[:, None]
                height[row, c] = np.maximum(height[row, c], (0.3 + 0.7 * rise[r, inside]) * face_h[r, inside] / 0.62)
            # In units, up from the map's bottom.
            k = 8.0 / SIZE
            # The copy whose middle is on the map (as `units` keeps one).
            back = SIZE if (x0 + x1) / 2 >= SIZE else 0.0
            shapes.append([((px - back) * k, 8.0 - py * k) for px, py in corners])
            x += length
        top = bottom
    # The gaps: deep shadow between the stones.
    gaps = ~covered
    color[gaps] = np.array([0.12, 0.1, 0.075], np.float32)
    grain = noise(rng, 2.0)
    height = np.clip(height, 0, 1.3) + 0.03 * grain * (height > 0)
    save(to_srgb(color), out / "ledgestone_color.jpg")
    save(normals_of(height, 8.0), out / "ledgestone_normal.jpg")
    ao = np.clip(0.3 + 0.7 * np.minimum(height, 1.0), 0, 1)
    save(packed(0.85 + 0.05 * grain, 0.9, ao, 0.0), out / "ledgestone_rough_ao.jpg")
    # Bottom left round to the top left: anticlockwise up the wall.
    write_units(out, "ledgestone", shapes)


def concrete_block(folder: Path, out: Path) -> None:
    """Grey concrete masonry units, 40 by 20 cm (7 across and 14 up a
    copy) in running bond with 1 cm tooled joints, each block's face a
    piece of the concrete photo (ambientCG Concrete017) a shade of its
    own. Writes the blocks' outlines too."""
    rng = np.random.default_rng(29)
    # Only the photo's light and dark, on a warm grey of the block's own.
    grey = to_linear(tiled(find(folder, "Concrete017", "Color"), 2, False))
    grey = grey @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    grey = (1.0 + 0.5 * (grey / max(float(grey.mean()), 1e-4) - 1.0))[..., None]
    across, up = 7, 14
    w, h = SIZE / across, SIZE / up
    joint = per_metre(0.01)
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    row = np.floor(yy / h)
    shift = (row % 2) * w / 2
    u = np.mod(xx + shift, w)
    v = np.mod(yy, h)
    edge = np.minimum(np.minimum(u, w - u), np.minimum(v, h - v))
    # A concave tooled joint: lowest in its middle, the block's arris
    # barely eased.
    height = np.where(edge > joint / 2, 1.0, 0.25 + 0.5 * (edge / (joint / 2)) ** 2).astype(np.float32)
    height = np.where(edge > joint / 2, 1.0 - 0.15 * np.exp(-(edge - joint / 2) / 1.5), height)
    block = (np.floor((xx + shift) / w) % across + row * across).astype(int)
    face = np.zeros((SIZE, SIZE, 3), np.float32)
    base = np.array([0.37, 0.36, 0.33], np.float32)
    for b in range(across * up):
        piece = picked(grey, rng, (SIZE, SIZE))
        mask = block == b
        face[mask] = piece[mask] * base * rng.uniform(0.9, 1.08)
    # Grey mortar close to the blocks' own colour, a little shaded in its
    # hollow.
    mortar = base * np.array([0.96, 0.97, 0.98], np.float32)
    color = np.where((edge > joint / 2)[..., None], face, mortar * (0.9 + 0.1 * height)[..., None])
    grain = noise(rng, 1.5)
    save(to_srgb(color * (1.0 + 0.04 * grain)[..., None]), out / "concrete_block_color.jpg")
    save(normals_of(height + 0.02 * grain, 4.0), out / "concrete_block_normal.jpg")
    ao = np.clip(0.8 + 0.2 * height, 0, 1)
    save(packed(0.9 + 0.04 * grain, 0.9, ao, 0.0), out / "concrete_block_rough_ao.jpg")
    k, j = 8.0 / across, 8.0 / up
    half = 0.01 / TILE_METRES * 8.0 / 2
    shapes = []
    for r in range(up):
        y0 = 8.0 - (r + 1) * j + half
        y1 = 8.0 - r * j - half
        offset = -(r % 2) * k / 2
        for c in range(across):
            x0 = offset + c * k + half
            x1 = offset + (c + 1) * k - half
            shapes.append([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    write_units(out, "concrete_block", shapes)


def coursed_units(folder: Path, out: Path, name: str) -> None:
    """Writes `<name>_units.json` for a set laid in level courses (cut
    stone): each course's bed joints where its displacement map's rows are
    lowest, and the blocks' head joints, course by course, where the
    columns across the middle of the course are; each block the box
    between them. Tracing the whole map as `units` does runs blocks
    together where a head joint is shallow."""
    set_id, copies, turn, *_ = PHOTOS[name]
    height = tiled(find(folder, set_id, "Displacement"), copies, turn, "L")
    near = int(SIZE / 32)

    def lowest(profile: np.ndarray, below: float) -> list[int]:
        n = len(profile)
        return [i for i in range(n) if profile[i] < below
                and profile[i] == profile[np.arange(i - near, i + near + 1) % n].min()]

    rows = height.mean(axis=1)
    beds = lowest(rows, rows.mean())
    scale, half = 8.0 / SIZE, 2
    shapes = []
    for top, bottom in zip(beds, beds[1:] + [beds[0] + SIZE]):
        middle = np.arange(top + (bottom - top) // 4, top + 3 * (bottom - top) // 4) % SIZE
        cols = height[middle].mean(axis=0)
        heads = lowest(cols, float(np.median(cols)) - 0.06)
        for left, right in zip(heads, heads[1:] + [heads[0] + SIZE]):
            x0, x1 = (left + half) * scale, (right - half) * scale
            y0, y1 = 8.0 - (bottom - half) * scale, 8.0 - (top + half) * scale
            # The copy whose middle is on the map.
            back = 8.0 if (x0 + x1) / 2 >= 8.0 else 0.0
            down = -8.0 if (y0 + y1) / 2 < 0.0 else 0.0
            shapes.append([(x0 - back, y0 - down), (x1 - back, y0 - down), (x1 - back, y1 - down), (x0 - back, y1 - down)])
    write_units(out, name, shapes)


def limewashed_brick(out: Path) -> None:
    """The red brick (`brick_*`, so its bricks stand where they did) under a
    worn limewash, brick by brick: some nearly bare, some thinly washed,
    many well covered, in broad patches where more has weathered off; the
    joints full of it."""
    import json

    rng = np.random.default_rng(31)
    color = to_linear(load(out / "brick_color.jpg"))
    normal = load(out / "brick_normal.jpg")
    rough_ao = load(out / "brick_rough_ao.jpg").copy()
    # Each brick's own wash: bare, thin or well covered.
    cover = np.full((SIZE, SIZE), -1.0, np.float32)
    clusters = noise(rng, 220.0)
    scale = SIZE / 8.0
    for shape in json.loads((out / "brick_units.json").read_text())["units"]:
        xs, ys = [x for x, _ in shape], [y for _, y in shape]
        pick = rng.uniform()
        # Bare bricks only in a few loose clusters, where more has
        # weathered off; thin ones scattered; the rest well covered.
        x, y = int(np.mean(xs) * scale) % SIZE, int((8.0 - np.mean(ys)) * scale) % SIZE
        bare = clusters[y, x] > 0.55 and pick < 0.45
        amount = rng.uniform(0.03, 0.25) if bare else rng.uniform(0.45, 0.7) if pick > 0.85 else rng.uniform(0.82, 0.97)
        c0, c1 = int(round(min(xs) * scale)), int(round(max(xs) * scale))
        r0, r1 = int(round((8.0 - max(ys)) * scale)), int(round((8.0 - min(ys)) * scale))
        rows = np.arange(r0, r1) % SIZE
        cols = np.arange(c0, c1) % SIZE
        cover[np.ix_(rows, cols)] = amount
    joints = cover < 0
    # Broad patches where more has weathered off, and a brushed speckle.
    patches = np.clip(0.9 + 0.3 * noise(rng, 260.0), 0.6, 1.0)
    speckle = 0.5 + 0.5 * noise(rng, 4.0)
    streak = noise(rng, 30.0)
    brushed = 0.75 + 0.5 * (0.5 + 0.5 * noise(rng, 14.0))
    wash = np.where(joints, 0.92, cover * patches * brushed + 0.12 * streak)
    wash = np.clip(wash + 0.12 * (speckle - 0.5), 0, 0.97)
    white = np.array([0.80, 0.78, 0.72], np.float32)
    washed = color * (1 - wash[..., None]) + white * wash[..., None] * (0.92 + 0.08 * speckle[..., None])
    save(to_srgb(washed), out / "limewashed_brick_color.jpg")
    # The wash softens the brick's surface a little where it's thick.
    n = normal * 2 - 1
    n[..., :2] *= (1.0 - 0.4 * wash)[..., None]
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    save((n + 1) / 2, out / "limewashed_brick_normal.jpg")
    rough_ao[..., 0] = np.clip(0.9 + 0.05 * speckle, 0, 1)
    save(rough_ao, out / "limewashed_brick_rough_ao.jpg")


def painted_brick(folder: Path, out: Path) -> None:
    """Brick under coats of white masonry paint: modular bricks (about 20
    by 6.7 cm a course, 14 across and 42 up a copy) in running bond, every
    course the same height bar a slight wobble, the paint filling the
    joints and rounding the arrises, so the joints are shallow, soft
    hollows; under it the faint grain of a brick photo (ambientCG
    Bricks060) and a roller stipple over all of it. White, so a tint
    paints it. Writes the bricks' outlines too."""
    rng = np.random.default_rng(37)
    set_id, *_ = PHOTOS["painted_brick"]
    grain = to_linear(tiled(find(folder, set_id, "Color"), 2, False))
    grain = grain @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    grain = grain / max(float(grain.mean()), 1e-4) - 1.0
    grain = grain - broad(grain, 20.0)
    across, up = 14, 42
    w, h = SIZE / across, SIZE / up
    joint = per_metre(0.009)
    brick = np.zeros((SIZE, SIZE), np.float32)
    shapes = []
    k = 8.0 / SIZE
    for r in range(up):
        offset = (r % 2) * w / 2
        for c in range(across):
            # A slight wobble: each brick's edges a fraction of a pixel off.
            x0 = offset + c * w + joint / 2 + rng.uniform(-0.4, 0.4)
            x1 = offset + (c + 1) * w - joint / 2 + rng.uniform(-0.4, 0.4)
            y0 = r * h + joint / 2 + rng.uniform(-0.25, 0.25)
            y1 = (r + 1) * h - joint / 2 + rng.uniform(-0.25, 0.25)
            rows = np.arange(int(np.floor(y0)), int(np.ceil(y1)))
            cols = np.arange(int(np.floor(x0)), int(np.ceil(x1)))
            # Edge pixels partly covered, so edges stay smooth.
            ry = np.clip(np.minimum(rows + 1 - y0, y1 - rows), 0, 1)
            cx = np.clip(np.minimum(cols + 1 - x0, x1 - cols), 0, 1)
            brick[np.ix_(rows % SIZE, cols % SIZE)] = np.maximum(
                brick[np.ix_(rows % SIZE, cols % SIZE)], ry[:, None] * cx[None, :]
            )
            # Up from the map's bottom, the copy whose middle is on it.
            back = SIZE if (x0 + x1) / 2 >= SIZE else 0.0
            ux0, ux1 = (x0 - back) * k, (x1 - back) * k
            uy0, uy1 = 8.0 - y1 * k, 8.0 - y0 * k
            shapes.append([(ux0, uy0), (ux1, uy0), (ux1, uy1), (ux0, uy1)])
    # Filled and rounded: blurred, then the joints only part as deep.
    soft = np.clip(broad(brick, 7.0), 0, 1)
    soft = soft * soft * (3 - 2 * soft)
    stipple = noise(rng, 2.5)
    roll = noise(rng, 90.0)
    height = 0.55 + 0.45 * soft + 0.012 * stipple + 0.01 * grain
    white = np.array([0.80, 0.79, 0.76], np.float32)
    shade = 0.9 + 0.1 * soft + 0.02 * stipple + 0.03 * roll + 0.03 * grain
    save(to_srgb(white * shade[..., None]), out / "painted_brick_color.jpg")
    save(normals_of(height, 5.0), out / "painted_brick_normal.jpg")
    ao = np.clip(0.8 + 0.2 * soft, 0, 1)
    save(packed(0.78 + 0.05 * stipple, 0.78, ao, 0.0), out / "painted_brick_rough_ao.jpg")
    write_units(out, "painted_brick", shapes)


def adobe(folder: Path, out: Path) -> None:
    """Adobe: earth plaster hand-floated over mud brick, warm earth orange
    with soft, broad swells and hollows and a few fine cracks, the fine
    grain of a plaster photo (ambientCG Plaster006) faint over it."""
    rng = np.random.default_rng(41)
    grain = to_linear(tiled(find(folder, "Plaster006", "Color"), 1, False))
    grain = grain @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    grain = grain / max(float(grain.mean()), 1e-4) - 1.0
    grain = grain - broad(grain, 40.0)
    swell = 0.6 * noise(rng, 300.0) + 0.3 * noise(rng, 110.0) + 0.1 * noise(rng, 35.0)
    # A few fine cracks, wandering, sometimes forking.
    cracks = Image.new("L", (SIZE * 2, SIZE * 2), 0)
    draw = ImageDraw.Draw(cracks)
    for _ in range(5):
        x, y = rng.uniform(0, SIZE), rng.uniform(0, SIZE)
        heading = rng.uniform(0, 2 * np.pi)
        for _ in range(int(rng.uniform(12, 35))):
            heading += rng.normal(0, 0.45)
            step = rng.uniform(3, 7)
            nx, ny = x + np.cos(heading) * step, y + np.sin(heading) * step
            for ox in (-SIZE, 0, SIZE):
                for oy in (-SIZE, 0, SIZE):
                    a = ((x % SIZE + ox) * 2, (y % SIZE + oy) * 2)
                    b = (a[0] + (nx - x) * 2, a[1] + (ny - y) * 2)
                    draw.line([a, b], fill=255, width=1)
            x, y = nx, ny
    crack = np.asarray(cracks.resize((SIZE, SIZE), Image.LANCZOS), np.float32) / 255.0
    earth = np.array([0.46, 0.18, 0.07], np.float32)
    mottle = noise(rng, 70.0)
    tone = 1.0 + 0.12 * swell + 0.06 * mottle + 0.1 * grain - 0.25 * crack
    save(to_srgb(earth * tone[..., None]), out / "adobe_color.jpg")
    # Swells broad enough to need a steep scale to show at all.
    broad_swell = noise(rng, 300.0) * 0.65 + noise(rng, 120.0) * 0.35
    height = 2.2 * broad_swell + 0.1 * swell + 0.04 * grain - 0.08 * crack
    save(normals_of(height, 3.0), out / "adobe_normal.jpg")
    ao = np.clip(1.0 - 0.4 * crack, 0, 1)
    save(packed(0.95 + 0.03 * noise(rng, 6.0), 0.95, ao, 0.0), out / "adobe_rough_ao.jpg")


def grain(folder: Path, set_id: str, turn: bool = False, contrast: float = 1.0) -> np.ndarray:
    """A wood or plaster photo's light and dark only, about 1, its broad
    patches taken out (`turn`: a quarter turn, grain running up)."""
    lum = to_linear(tiled(find(folder, set_id, "Color"), 1, turn)) @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    lum = lum / np.maximum(broad(lum, SIZE / 2), 1e-4)
    return 1.0 + contrast * (lum - 1.0)


def rows_up(y: float) -> float:
    """The picture row (from the top) `y` units up from the map's bottom."""
    return SIZE - y * SIZE / 8.0


def shiplap(folder: Path, out: Path) -> None:
    """Shiplap: 16 flat boards to a copy (17.5 cm), each over a 1 cm
    shadow gap at its foot (where `relief.rs` `SHIPLAP` leaves the board
    below showing), one butt joint a course, painted white over a faint
    grain (ambientCG Wood048), so a tint paints it."""
    rng = np.random.default_rng(43)
    wood = grain(folder, "Wood048", contrast=0.25)
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    up = (SIZE - yy) * 8.0 / SIZE
    within = np.mod(up, 0.5)
    course = np.floor(up / 0.5).astype(int)
    gap = within < 0.03
    joints = rng.uniform(0, SIZE, 16)
    seam = np.abs(((xx - joints[course % 16]) + SIZE / 2) % SIZE - SIZE / 2) < 0.8
    white = np.array([0.80, 0.79, 0.76], np.float32)
    shade = 0.95 + 0.05 * wood + 0.02 * noise(rng, 60.0)
    # The paint's soft shadow just under each board's foot and over its top.
    shade = np.where(gap, 0.3 + 0.25 * within / 0.03, shade)
    shade = np.where(seam & ~gap, shade * 0.75, shade)
    save(to_srgb(white * shade[..., None]), out / "shiplap_color.jpg")
    height = np.where(gap, 0.0, 1.0) + 0.01 * wood - 0.3 * seam
    save(normals_of(broad(height, 1.5), 3.0), out / "shiplap_normal.jpg")
    ao = np.where(gap, 0.45, 1.0) * np.where(seam, 0.85, 1.0)
    save(packed(0.72 + 0.03 * wood, 0.7, ao, 0.0), out / "shiplap_rough_ao.jpg")


def streaks(rng: np.random.Generator, along: float, across: float, turn: bool = False) -> np.ndarray:
    """Seamless fine streaks, -1 to 1: noise about `along` pixels long and
    `across` pixels thick, running across the map (`turn`: up it), as wood
    grain looks along a peeled log or a clean board."""
    values = rng.standard_normal((SIZE, SIZE)).astype(np.float32)
    f = np.fft.fftfreq(SIZE)
    sx, sy = (across, along) if turn else (along, across)
    kernel = np.exp(-2.0 * (np.pi / 6.0) ** 2 * ((sx * f[None, :]) ** 2 + (sy * f[:, None]) ** 2))
    values = np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))
    return values / max(np.abs(values).max(), 1e-6)


def knot(px: np.ndarray, py: np.ndarray, cx: float, cy: float, rx: float, ry: float) -> tuple[np.ndarray, np.ndarray]:
    """A knot at (`cx`, `cy`) units, `rx` by `ry`, over the map's points
    (`px`, `py`, units, wrapping round): how dark (its core 1, a ring and
    a faint halo round it) and how far it is in (0 in its middle, 1 at
    its edge, more outside)."""
    dx = (px - cx + 4.0) % 8.0 - 4.0
    dy = (py - cy + 4.0) % 8.0 - 4.0
    d = np.sqrt((dx / rx) ** 2 + (dy / ry) ** 2)
    core = np.clip(1.3 - d, 0, 1) ** 0.6
    ring = np.exp(-(((d - 1.0) / 0.18) ** 2)) * 0.6
    halo = np.exp(-(((d - 1.0) / 1.2) ** 2)) * 0.25 * (d > 1)
    return np.maximum(core, np.maximum(ring, halo)), d


def tongue_and_groove(folder: Path, out: Path) -> None:
    """Tongue and groove: 20 upright boards to a copy (14 cm) butting
    tightly, a fine V at each joint where `relief.rs` `TONGUE_AND_GROOVE`
    chamfers them, each clear-finished western red cedar a shade of its
    own (warm pink tan to reddish brown), its grain running up (ambientCG
    Wood026's fine light and dark, over drawn streaks) and a few dark
    knots."""
    rng = np.random.default_rng(47)
    wood = grain(folder, "Wood026", True, 0.6)
    lines = streaks(rng, 160.0, 2.0, turn=True)
    broadly = streaks(rng, 400.0, 18.0, turn=True)
    across = 20
    w = SIZE / across
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    px = xx * 8.0 / SIZE
    py = (SIZE - yy) * 8.0 / SIZE
    board = np.floor(xx / w).astype(int)
    edge = np.minimum(np.mod(xx, w), w - np.mod(xx, w))
    cedar = np.array([0.66, 0.36, 0.22], np.float32)
    figure = np.clip(wood, 0.5, 1.6) * (1.0 + 0.07 * lines + 0.08 * broadly)
    face = np.zeros((SIZE, SIZE, 3), np.float32)
    dark = np.zeros((SIZE, SIZE), np.float32)
    for b in range(across):
        mask = board == b
        red = rng.uniform(0.0, 1.0) ** 1.5
        tone = np.array([1.0, 1.0 - 0.28 * red, 1.0 - 0.38 * red], np.float32) * rng.uniform(0.82, 1.08)
        face[mask] = (cedar * tone * figure[..., None])[mask]
        for _ in range(int(rng.integers(0, 3))):
            # Along a board, a knot is round-ish and a little taller than wide.
            cx = (b + rng.uniform(0.3, 0.7)) * 8.0 / across
            cy = rng.uniform(0, 8.0)
            r = rng.uniform(0.035, 0.07)
            k, _ = knot(px, py, cx, cy, r, r * rng.uniform(1.1, 1.5))
            dark = np.maximum(dark, k * mask)
    knot_color = np.array([0.16, 0.07, 0.035], np.float32)
    face = face * (1 - dark[..., None]) + knot_color * dark[..., None]
    groove = per_metre(0.003)
    v = np.clip(edge / groove, 0, 1)
    color = face * (0.55 + 0.45 * v)[..., None]
    save(to_srgb(color), out / "tongue_and_groove_color.jpg")
    height = v + 0.015 * wood - 0.02 * dark
    save(normals_of(height, 2.0), out / "tongue_and_groove_normal.jpg")
    save(packed(0.62 + 0.05 * wood, 0.6, 0.75 + 0.25 * v, 0.0), out / "tongue_and_groove_rough_ao.jpg")


def fish_scale_shingles(folder: Path, out: Path) -> None:
    """Fish-scale shingles: 5 inch (12.7 cm) round-butt shingles, 22 to a
    copy across and 22 courses up, each course over the joints of the one
    below, painted white over a faint grain (ambientCG Wood048), each a
    shade of its own; a soft shadow under each round butt. Writes each
    shingle's exposed outline (straight sides down to its round butt) as
    its unit."""
    rng = np.random.default_rng(53)
    wood = grain(folder, "Wood048", True, 0.3)
    n = 22
    w = 8.0 / n
    r = w / 2
    gap = 0.012
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    px = xx * 8.0 / SIZE
    py = (SIZE - yy) * 8.0 / SIZE
    shade = np.full((SIZE, SIZE), 0.5, np.float32)
    height = np.zeros((SIZE, SIZE), np.float32)
    covered = np.zeros((SIZE, SIZE), bool)
    course = np.full((SIZE, SIZE), -1, np.int32)
    shapes = []
    tones = {(k, i): rng.uniform(0.9, 1.04) for k in range(n) for i in range(n)}
    # Courses from the top down, so each lies over the one below it, the
    # copy above's before this one's and this one's before the copy
    # below's, so the seam between copies is lapped like any other.
    for oy in (8.0, 0.0, -8.0):
        for k in reversed(range(n)):
            foot = k * w
            offset = (k % 2) * r
            for i in range(-1, n + 1):
                left = offset + i * w + gap / 2
                right = offset + (i + 1) * w - gap / 2
                middle = (left + right) / 2
                if not -r < middle < 8.0 + r:
                    continue
                radius = (right - left) / 2
                # It runs on up under the next course's round butts, so the
                # face between them is its own, never the backing.
                top = foot + w + radius - gap / 2
                # Its exposed shape: from its top down its sides to a round
                # butt at `foot`.
                for ox in (-8.0, 0.0, 8.0):
                    cx, cy = middle + ox, foot + radius + oy
                    inside = (np.abs(px - cx) <= radius) & (py <= top + oy) & (
                        (py >= cy) | ((px - cx) ** 2 + (py - cy) ** 2 <= radius**2)
                    ) & ~covered
                    if not inside.any():
                        continue
                    # Lighter in its middle, darker towards its round edge.
                    d = np.sqrt((px - cx) ** 2 + np.minimum(py - cy, 0) ** 2) / radius
                    tone = tones[(k, i % n)]
                    shade[inside] = (tone * (0.97 - 0.12 * d**3))[inside]
                    height[inside] = (1.0 - 0.25 * d**4)[inside]
                    covered |= inside
                    course[inside] = k + n * int(oy / 8.0)
                if oy == 0.0 and 0.0 <= middle < 8.0:
                    # Anticlockwise: from the butt's left round its bottom to
                    # its right, then up and across its top.
                    outline = [(middle - radius, foot + radius)] + [
                        (middle - radius * np.cos(a), foot + radius - radius * np.sin(a)) for a in np.linspace(0, np.pi, 9)[1:-1]
                    ] + [(middle + radius, foot + radius), (middle + radius, foot + w - gap / 2), (middle - radius, foot + w - gap / 2)]
                    shapes.append(outline)
    # A thin shadow on the course below just under each round butt: how
    # many rows up the next course's shingle is, within a few.
    shadow = np.zeros((SIZE, SIZE), np.float32)
    for rows in range(1, 7):
        above = np.roll(course, rows, axis=0)
        under = (above != course) & (above >= 0) & (shadow == 0)
        shadow[under] = 1.0 - (rows - 1) / 6.0
    shade = shade * (1.0 - 0.45 * shadow) * (0.97 + 0.03 * wood)
    height = height - 0.3 * shadow
    white = np.array([0.80, 0.79, 0.76], np.float32)
    save(to_srgb(white * shade[..., None]), out / "fish_scale_shingles_color.jpg")
    save(normals_of(broad(height, 1.5) + 0.01 * wood, 4.0), out / "fish_scale_shingles_normal.jpg")
    ao = np.clip(0.55 + 0.45 * height, 0, 1) * (1.0 - 0.3 * shadow)
    save(packed(0.75 + 0.03 * wood, 0.72, ao, 0.0), out / "fish_scale_shingles_rough_ao.jpg")
    write_units(out, "fish_scale_shingles", shapes)


def half_timber(folder: Path, out: Path) -> None:
    """Half-timber: dark oak timbers (ambientCG Wood026's grain) framing
    cream lime plaster (ambientCG Plaster003), plain bays as on most
    Tudor-style houses: a beam across at each storey's foot (each copy's
    bottom, 2.8 m), a post every 0.7 m and a rail a little over a metre up
    between them, no braces. Writes each timber's outline (convex, ending
    on the ones it meets) as its unit."""
    rng = np.random.default_rng(59)
    T = 0.6
    P = 0.5
    rail = (3.0, 3.0 + 0.8 * T)
    tiny = 0.012
    timbers = []  # (outline in units, grain runs up)
    # The beam across each storey's foot, over the copy's seam.
    timbers.append(([(-0.0, -T / 2), (8.0, -T / 2), (8.0, T / 2), (0.0, T / 2)], False))
    for post in (0.0, 2.0, 4.0, 6.0):
        timbers.append(([(post - P / 2, T / 2 + tiny), (post + P / 2, T / 2 + tiny), (post + P / 2, 8.0 - T / 2 - tiny), (post - P / 2, 8.0 - T / 2 - tiny)], True))
        left, right = post + P / 2 + tiny, post + 2.0 - P / 2 - tiny
        timbers.append(([(left, rail[0]), (right, rail[0]), (right, rail[1]), (left, rail[1])], False))
    plaster = grain(folder, "Plaster003", contrast=1.0)
    plaster_n = tiled(find(folder, "Plaster003", "NormalGL"), 1, False)
    along = grain(folder, "Wood026", False, 1.2)
    up = grain(folder, "Wood026", True, 1.2)
    color = (np.array([0.76, 0.71, 0.58], np.float32) * (0.92 + 0.08 * plaster + 0.04 * noise(rng, 120.0))[..., None]).astype(np.float32)
    height = np.zeros((SIZE, SIZE), np.float32)
    is_timber = np.zeros((SIZE, SIZE), bool)
    image = Image.new("L", (SIZE, SIZE), 0)
    shapes = []
    for outline, runs_up in timbers:
        shapes.append(outline)
        mask_img = Image.new("L", (SIZE * 3, SIZE * 3), 0)
        draw = ImageDraw.Draw(mask_img)
        for ox in (-8.0, 0.0, 8.0):
            for oy in (-8.0, 0.0, 8.0):
                draw.polygon([((x + ox + 8.0) * SIZE / 8.0, (8.0 - (y + oy) + 8.0) * SIZE / 8.0 - SIZE) for x, y in outline], fill=255)
        big = np.asarray(mask_img, np.float32) / 255.0
        mask = big[SIZE : 2 * SIZE, SIZE : 2 * SIZE] if big.shape[0] == 3 * SIZE else big[:SIZE, :SIZE]
        # The timber's colour reaches a little past its outline, so the
        # sides the wall builds from that outline are timber, not plaster.
        inside = broad(mask, 6.0) > 0.03
        g = up if runs_up else along
        tone = rng.uniform(0.85, 1.15)
        dark = np.array([0.075, 0.05, 0.034], np.float32) * tone
        color[inside] = (dark * g[..., None])[inside]
        is_timber |= inside
    # A dark line where plaster meets timber, and the timbers' eased edges.
    edge = broad(is_timber.astype(np.float32), 4.0)
    rim = np.clip(edge * (1 - edge) * 4, 0, 1)
    color = color * (1 - 0.35 * rim * ~is_timber)[..., None]
    # The timbers' grain only: the wall's relief makes their edges, and a
    # slope here would tilt the light on the sides it builds there.
    height = np.where(is_timber, 0.03 * (up - 1.0), 0.0)
    timber_n = normals_of(height, 4.0)
    soft = plaster_n * 2 - 1
    soft[..., :2] *= 0.5
    soft = (soft / np.linalg.norm(soft, axis=-1, keepdims=True) + 1) / 2
    normal = np.where(is_timber[..., None], timber_n, soft)
    save(to_srgb(color), out / "half_timber_color.jpg")
    save(normal, out / "half_timber_normal.jpg")
    ao = np.clip(1.0 - 0.3 * rim, 0, 1)
    rough = np.where(is_timber, 0.8, 0.93)
    save(packed(rough, 0.88, ao, 0.0), out / "half_timber_rough_ao.jpg")
    write_units(out, "half_timber", shapes)


# A log wall's logs from the copy's foot up, each (half its height, units),
# as `relief.rs` `LOGS` rounds them: thick, middling and thin.
LOG_HALVES = [0.425, 0.405, 0.425, 0.385, 0.405, 0.425, 0.385, 0.425, 0.405]


def logs(folder: Path, out: Path) -> None:
    """A log wall: 9 round peeled logs to a copy (31 cm a course, where
    `relief.rs` `LOGS` rounds them, of three thicknesses), pale peeled
    pine with long fine streaks (and the faint light and dark of ambientCG
    Wood063), each a tone of its own, with knots, long fine checks along
    them and a tight dark joint between."""
    rng = np.random.default_rng(61)
    wood = grain(folder, "Wood063", False, 0.35)
    fine = streaks(rng, 220.0, 1.6)
    broadly = streaks(rng, 500.0, 14.0)
    spacing = 8.0 / 9.0
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    px = xx * 8.0 / SIZE
    up = (SIZE - yy) * 8.0 / SIZE
    within = np.mod(up, spacing)
    log = np.floor(up / spacing).astype(int) % 9
    half = np.array(LOG_HALVES, np.float32)[log]
    # How far from the log's middle line, 0 there and 1 at its top and foot.
    across = np.abs(within - spacing / 2) / half
    joint = across >= 1.0
    peeled = np.array([0.8, 0.46, 0.15], np.float32)
    face = np.zeros((SIZE, SIZE, 3), np.float32)
    dark = np.zeros((SIZE, SIZE), np.float32)
    for k in range(9):
        mask = log == k
        tone = rng.uniform(0.8, 1.1)
        warm = rng.uniform(-1.0, 1.0)
        hue = np.array([1.0, 1.0 - 0.06 * warm, 1.0 - 0.18 * warm], np.float32) * tone
        face[mask] = (peeled * hue)[None, :].repeat(mask.sum(), 0)
        middle = k * spacing + spacing / 2
        for _ in range(int(rng.integers(1, 4))):
            cx = rng.uniform(0, 8.0)
            cy = middle + rng.uniform(-0.5, 0.5) * LOG_HALVES[k]
            r = rng.uniform(0.035, 0.08)
            kn, _ = knot(px, up, cx, cy, r * rng.uniform(1.0, 1.4), r)
            dark = np.maximum(dark, kn * mask)
    face = face * (np.clip(wood, 0.6, 1.4) * (1.0 + 0.06 * fine + 0.08 * broadly))[..., None]
    knot_color = np.array([0.2, 0.1, 0.04], np.float32)
    face = face * (1 - 0.85 * dark[..., None]) + knot_color * 0.85 * dark[..., None]
    # Long fine checks (drying cracks) along the logs, mostly near their
    # middle where the round faces out.
    checks = Image.new("L", (SIZE, SIZE), 0)
    draw = ImageDraw.Draw(checks)
    for _ in range(26):
        k = int(rng.integers(0, 9))
        y = rows_up(k * spacing + spacing / 2 + rng.uniform(-0.55, 0.55) * LOG_HALVES[k])
        x = rng.uniform(0, SIZE)
        length = rng.uniform(200, 700)
        drift = rng.uniform(-4, 4)
        points = [(x + t, y + drift * t / length + 1.2 * np.sin(t / 55 + k)) for t in np.linspace(0, length, 24)]
        width = 1 if rng.uniform() < 0.7 else 2
        for ox in (-SIZE, 0, SIZE):
            draw.line([(cx + ox, cy) for cx, cy in points], fill=255, width=width)
    check = np.asarray(checks.filter(ImageFilter.GaussianBlur(0.5)), np.float32) / 255.0
    check = check * ~joint
    # The joint between logs: tight and in shadow; the log darkens a
    # little towards it, where it rounds away from the light.
    rim = np.clip((across - 0.82) / 0.18, 0, 1) * ~joint
    joint_color = np.array([0.09, 0.065, 0.045], np.float32)
    color = face * (1 - 0.55 * check)[..., None] * (1 - 0.25 * rim)[..., None]
    color = np.where(joint[..., None], joint_color, color)
    save(to_srgb(color), out / "logs_color.jpg")
    height = np.where(joint, 0.0, 1.0) + 0.02 * fine - 0.4 * check - 0.03 * dark
    save(normals_of(broad(height, 1.5), 3.0), out / "logs_normal.jpg")
    ao = np.where(joint, 0.5, 1.0) * (1 - 0.4 * check) * (1 - 0.2 * rim)
    save(packed(np.where(joint, 0.95, 0.72 + 0.05 * fine), 0.8, ao, 0.0), out / "logs_rough_ao.jpg")


def filled_pits(out: Path, name: str, width: int = 9) -> None:
    """Fills most of the small dark pits in a stone photo's maps (those
    narrower than `width` pixels and well darker than round them), with
    the colour and a flat normal from round them."""
    color = load(out / f"{name}_color.jpg")
    normal = load(out / f"{name}_normal.jpg")
    lum = color @ np.array([0.2126, 0.7152, 0.0722], np.float32)

    def spread(values: np.ndarray, pick) -> np.ndarray:
        result = values
        for axis in (0, 1):
            rolled = [np.roll(result, k, axis=axis) for k in range(-(width // 2), width // 2 + 1)]
            result = pick(np.stack(rolled), axis=0)
        return result

    # A grey closing: what the stone would be with the dark spots gone.
    closed = spread(spread(lum, np.max), np.min)
    pit = np.clip((closed - lum - 0.04) / 0.08, 0, 1)
    pit = np.clip(broad(pit, 3.0) * 1.5, 0, 1)
    keep = 1.0 - pit
    weight = np.maximum(broad(keep, 24.0), 1e-3)
    round_them = np.stack([broad(color[..., c] * keep, 24.0) / weight for c in range(3)], axis=-1)
    save(color * keep[..., None] + round_them * pit[..., None], out / f"{name}_color.jpg")
    flat = np.array([0.5, 0.5, 1.0], np.float32)
    save(normal * keep[..., None] + flat * pit[..., None], out / f"{name}_normal.jpg")


# Finishes whose bricks or stones stand out of the wall as real shapes
# (`floor_plan/wall_sides/relief.rs` `Relief::Units`): our name -> (how
# far over the displacement map's local level a pixel must be to count as
# brick or stone, the smallest one kept in m², whether each is kept as its
# box (bricks) or its outline (stones)).
UNITS = {
    "fieldstone": (0.02, 0.01, False),
}


def components(mask: np.ndarray) -> list[np.ndarray]:
    """Each piece of `mask` (a map that repeats), as its pixels' (row,
    column), a piece over an edge carried on past it: each once, the copy
    whose middle is in the map."""
    size = mask.shape[0]
    big = np.tile(mask, (3, 3))
    seen = np.zeros(big.shape, bool)
    found = []
    for y0, x0 in zip(*np.nonzero(mask)):
        y0, x0 = y0 + size, x0 + size
        if seen[y0, x0]:
            continue
        seen[y0, x0] = True
        todo, pixels = [(y0, x0)], []
        while todo:
            y, x = todo.pop()
            pixels.append((y, x))
            for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if 0 <= yy < 3 * size and 0 <= xx < 3 * size and big[yy, xx] and not seen[yy, xx]:
                    seen[yy, xx] = True
                    todo.append((yy, xx))
        pixels = np.array(pixels) - size
        middle = pixels.mean(axis=0)
        if 0 <= middle[0] < size and 0 <= middle[1] < size:
            found.append(pixels)
    return found


def hull(points: np.ndarray) -> np.ndarray:
    """The convex hull of `points` (x, y), anticlockwise (monotone chain)."""
    pts = sorted(set(map(tuple, points.tolist())))
    if len(pts) < 3:
        return np.array(pts, np.float32)

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower, upper = [], []
    for p in pts:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(pts):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return np.array(lower[:-1] + upper[:-1], np.float32)


def fewer(polygon: np.ndarray, most: int) -> np.ndarray:
    """`polygon` (convex) with its least telling corners dropped, one at a
    time (the one cutting the least area off), down to `most`."""
    poly = list(polygon)
    while len(poly) > most:
        def area(i):
            a, b, c = poly[i - 1], poly[i], poly[(i + 1) % len(poly)]
            return abs((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
        poly.pop(min(range(len(poly)), key=area))
    return np.array(poly, np.float32)


def overlap(a: np.ndarray, b: np.ndarray) -> bool:
    """Whether the convex polygons `a` and `b` overlap (no line between
    them along any of their sides' normals)."""
    for poly in (a, b):
        for i in range(len(poly)):
            edge = poly[(i + 1) % len(poly)] - poly[i]
            axis = np.array([-edge[1], edge[0]])
            pa, pb = a @ axis, b @ axis
            if pa.max() <= pb.min() + 1e-6 or pb.max() <= pa.min() + 1e-6:
                return False
    return True


def merged(shapes: list[np.ndarray], boxes: bool) -> list[np.ndarray]:
    """`shapes` with any that overlap joined into one (their box, or the
    hull of both), until none do: two shapes in one place would stand
    their faces in one plane."""
    shapes = list(shapes)
    joined = True
    while joined:
        joined = False
        for i in range(len(shapes)):
            for j in range(i + 1, len(shapes)):
                if overlap(shapes[i], shapes[j]):
                    both = np.concatenate([shapes[i], shapes[j]])
                    if boxes:
                        (x0, y0), (x1, y1) = both.min(axis=0), both.max(axis=0)
                        shape = np.array([[x0, y1], [x1, y1], [x1, y0], [x0, y0]], np.float32)
                    else:
                        shape = fewer(hull(both), 10)
                    shapes[i] = shape
                    shapes.pop(j)
                    joined = True
                    break
            if joined:
                break
    return shapes


def units(folder: Path, out: Path, only: set | None = None) -> None:
    """Writes `<name>_units.json` for each of UNITS: its bricks or stones
    found in its set's displacement map (as the colour map lays it), each
    a convex outline in units (8 to a copy of the map) across and up from
    the map's bottom left, so the wall's shapes stand where the picture
    draws them."""
    import json

    scale = 8.0 / SIZE
    for name, (over, smallest, boxes) in UNITS.items():
        if only and name not in only:
            continue
        set_id, copies, turn, *_ = PHOTOS[name]
        height = tiled(find(folder, set_id, "Displacement"), copies, turn, "L")
        level = broad(height, SIZE / copies / 6)
        mask = height - level > over
        least = smallest / (TILE_METRES / SIZE) ** 2
        shapes = []
        for pixels in components(mask):
            if len(pixels) < least:
                continue
            rows, cols = pixels[:, 0], pixels[:, 1]
            if boxes:
                # Its box, a pixel in from each side, as the mortar's edge
                # wanders.
                x0, x1 = cols.min() + 1, cols.max()
                y0, y1 = rows.min() + 1, rows.max()
                corners = np.array([[x0, y1], [x1, y1], [x1, y0], [x0, y0]], np.float32)
            else:
                corners = fewer(hull(np.stack([cols, rows], axis=1)), 10)
            shapes.append(corners)
        found = []
        for corners in merged(shapes, boxes):
            # Picture (column, row) to (across, up): rows run down from the
            # map's top, so up is 8 less the row, which turns the corners'
            # order round: anticlockwise again, reversed.
            if not boxes:
                corners = corners[::-1]
            found.append([[round(float(x) * scale, 3), round(8.0 - float(y) * scale, 3)] for x, y in corners])
        (out / f"{name}_units.json").write_text(json.dumps({"tile": 8, "units": found}, separators=(",", ":")) + "\n")


def standard_brick(folder: Path, out: Path) -> None:
    """Red clay brick in running bond at its real size: 215 x 65 mm bricks
    with 10 mm joints (38 courses and 12 bricks to a copy, so 2.8 m holds
    whole ones: 64 x 223 mm and 9.7 mm joints), each brick's face cut from
    a whole brick of ambientCG Bricks101 (a photo of mixed lengths, too
    big at one copy to a map and its pattern wrong at two), in its own
    shade, set in that photo's mortar, with eased edges. Writes the maps and
    `brick_units.json` (each brick's rectangle, the shapes `relief.rs`
    stands out of the wall)."""
    import json

    set_id = CUT_FROM["brick"]
    rng = np.random.default_rng(23)
    photo = {kind: np.asarray(Image.open(find(folder, set_id, kind)).convert(mode), np.float32) / 255.0
             for kind, mode in (("Color", "RGB"), ("NormalGL", "RGB"), ("Roughness", "L"),
                                ("AmbientOcclusion", "L"), ("Displacement", "L"))}
    big = photo["Displacement"].shape[0]
    # The photo's bricks: raised pieces of its displacement, cut in from
    # their edges so no mortar comes with them.
    level = broad_any(photo["Displacement"], big / 6)
    mask = photo["Displacement"] - level > 0.0
    faces = []
    for pixels in components(mask):
        rows, cols = pixels[:, 0], pixels[:, 1]
        y0, y1, x0, x1 = rows.min() + 5, rows.max() - 5, cols.min() + 6, cols.max() - 6
        if y1 - y0 < 40 or x1 - x0 < 120 or y0 < 0 or x0 < 0 or y1 >= big or x1 >= big:
            continue
        # Whole bricks only: mostly raised inside their box.
        if mask[y0:y1, x0:x1].mean() < 0.97:
            continue
        faces.append((y0, y1, x0, x1))
    mortar_color = np.median(photo["Color"][~mask], axis=0)
    lums = [float((to_linear(photo["Color"][y0:y1, x0:x1]) @ np.array([0.2126, 0.7152, 0.0722], np.float32)).mean())
            for y0, y1, x0, x1 in faces]
    typical = float(np.median(lums))
    courses, across = 38, 12
    h, w = SIZE / courses, SIZE / across
    joint = per_metre(0.0097)
    color = np.empty((SIZE, SIZE, 3), np.float32)
    normal = np.empty((SIZE, SIZE, 3), np.float32)
    rough = np.empty((SIZE, SIZE), np.float32)
    ao = np.empty((SIZE, SIZE), np.float32)
    # The mortar: the photo's colour with a little sandy noise.
    grain = noise(rng, 6.0)
    color[:] = to_linear(mortar_color) * (1.0 + 0.08 * grain)[..., None]
    normal[:] = normals_of(grain * 0.5 + 0.5, 1.2)
    rough[:] = 0.95
    ao[:] = 0.7
    height = np.zeros((SIZE, SIZE), np.float32)
    units = []
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    for row in range(courses):
        shift = (row % 2) * w / 2
        for k in range(across):
            x0 = k * w + shift + joint / 2
            y0 = row * h + joint / 2
            bw, bh = w - joint, h - joint
            fy0, fy1, fx0, fx1 = faces[rng.integers(len(faces))]
            # The face resized to the brick, a pixel bigger each side
            # than its cell, then laid wrapping round the map.
            cols = int(np.ceil(bw)) + 2
            rows_ = int(np.ceil(bh)) + 2
            def cut(values):
                piece = values[fy0:fy1, fx0:fx1]
                mode = "RGB" if piece.ndim == 3 else "L"
                image = Image.fromarray(np.clip(piece * 255 + 0.5, 0, 255).astype(np.uint8), mode)
                return np.asarray(image.resize((cols, rows_), Image.LANCZOS), np.float32) / 255.0
            tone = rng.uniform(0.82, 1.12) * np.array([1.0, rng.uniform(0.95, 1.04), rng.uniform(0.92, 1.05)], np.float32)
            face_color = to_linear(cut(photo["Color"]))
            # The photo's darkest and palest bricks brought most of the
            # way to the rest (laid in a repeat they'd stand out).
            lum = float((face_color @ np.array([0.2126, 0.7152, 0.0722], np.float32)).mean())
            face_color = face_color * (typical / max(lum, 1e-4)) ** 0.7 * tone
            face_normal = cut(photo["NormalGL"])
            face_rough = cut(photo["Roughness"])
            face_ao = cut(photo["AmbientOcclusion"])
            r0, c0 = int(np.floor(y0)), int(np.floor(x0))
            for i in range(rows_):
                for_rows = (r0 + i) % SIZE
                v = r0 + i + 0.5 - y0
                if v < 0 or v > bh:
                    continue
                c = (c0 + np.arange(cols)) % SIZE
                u = c0 + np.arange(cols) + 0.5 - x0
                inside = (u >= 0) & (u <= bw)
                cc = c[inside]
                color[for_rows, cc] = face_color[i, inside]
                normal[for_rows, cc] = face_normal[i, inside]
                rough[for_rows, cc] = face_rough[i, inside]
                ao[for_rows, cc] = face_ao[i, inside]
                # Eased edges: up over 1.5 px from the joint.
                edge = np.minimum(np.minimum(u[inside], bw - u[inside]), min(v, bh - v))
                height[for_rows, cc] = np.clip(edge / 1.5, 0, 1)
            scale = 8.0 / SIZE
            ax0, ax1 = x0 * scale, (x0 + bw) * scale
            up0, up1 = 8.0 - (y0 + bh) * scale, 8.0 - y0 * scale
            units.append([[round(ax0, 3), round(up0, 3)], [round(ax1, 3), round(up0, 3)],
                          [round(ax1, 3), round(up1, 3)], [round(ax0, 3), round(up1, 3)]])
    edges = normals_of(height, 2.0) * 2 - 1
    base = normal * 2 - 1
    combined = base + edges * np.array([1, 1, 0], np.float32)
    combined /= np.linalg.norm(combined, axis=-1, keepdims=True)
    ao = ao * (0.75 + 0.25 * height)
    save(to_srgb(color), out / "brick_color.jpg")
    save((combined + 1) / 2, out / "brick_normal.jpg")
    save(packed(rough, 0.85, ao, 0.0), out / "brick_rough_ao.jpg")
    (out / "brick_units.json").write_text(json.dumps({"tile": 8, "units": units}, separators=(",", ":")) + "\n")


def broad_any(values: np.ndarray, width: float) -> np.ndarray:
    """[`broad`] for a map of any size."""
    sigma = width / 6.0
    f = np.fft.fftfreq(values.shape[0])
    kernel = np.exp(-2.0 * (np.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(values) * kernel))


def concrete_marks(out: Path) -> None:
    """Board-formed concrete's form joints (panels 1.4 m square) and tie
    holes, pressed into the baked photo."""
    color = to_linear(load(out / "concrete_color.jpg"))
    normal = load(out / "concrete_normal.jpg")
    yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
    panel = SIZE / 2
    u, v = np.mod(xx, panel), np.mod(yy, panel)
    joint = np.minimum(np.minimum(u, panel - u), np.minimum(v, panel - v))
    height = np.clip(joint / 2.0, 0, 1)
    # Three by two tie holes in each panel.
    holes = np.ones_like(height)
    for i in range(3):
        for j in range(2):
            hx, hy = (i + 0.5) * panel / 3, (j + 0.5) * panel / 2
            d = np.hypot(np.mod(xx - hx + panel / 2, panel) - panel / 2,
                         np.mod(yy - hy + panel / 2, panel) - panel / 2)
            holes = np.minimum(holes, np.clip((d - 5.0) / 3.0, 0, 1))
    height = height * (0.4 + 0.6 * holes)
    color *= (0.55 + 0.45 * height)[..., None]
    extra = normals_of(height, 3.0) * 2 - 1
    base = normal * 2 - 1
    combined = base + extra * np.array([1, 1, 0])
    combined /= np.linalg.norm(combined, axis=-1, keepdims=True)
    save(to_srgb(color), out / "concrete_color.jpg")
    save((combined + 1) / 2, out / "concrete_normal.jpg")
    rough_ao = load(out / "concrete_rough_ao.jpg")
    rough_ao = rough_ao.copy()
    rough_ao[..., 1] *= 0.5 + 0.5 * height
    save(rough_ao, out / "concrete_rough_ao.jpg")


# The drawn finishes, by name: each made from the download folder and
# what's already baked.
DRAWN = {
    # First: the limewashed brick is drawn over it.
    "brick": standard_brick,
    "concrete_marks": lambda folder, out: concrete_marks(out),
    "lap_lines": lambda folder, out: lap_lines(out),
    "wood_shingles": lambda folder, out: shingles(out),
    "subway_tile": lambda folder, out: subway_tile(out),
    "awning_canvas": lambda folder, out: awning_canvas(out),
    "cathedral_glass": lambda folder, out: cathedral_glass(out),
    "floral_wallpaper": lambda folder, out: floral_wallpaper(out),
    "geometric_wallpaper": lambda folder, out: geometric_wallpaper(out),
    "wainscoting": lambda folder, out: wainscoting(out),
    "ashlar": lambda folder, out: (coursed_units(folder, out, "ashlar"), filled_pits(out, "ashlar")),
    "ledgestone": ledgestone,
    "concrete_block": concrete_block,
    "limewashed_brick": lambda folder, out: limewashed_brick(out),
    "painted_brick": painted_brick,
    "adobe": adobe,
    "shiplap": shiplap,
    "tongue_and_groove": tongue_and_groove,
    "fish_scale_shingles": fish_scale_shingles,
    "half_timber": half_timber,
    "logs": logs,
}


def bake(folder: Path, out: Path, only: set | None = None) -> None:
    """Bakes every finish, or the ones named in `only` (photo finishes by
    name, drawn ones by their DRAWN name)."""
    for name, (set_id, copies, turn, flatten, target, rough_mean) in PHOTOS.items():
        if only and name not in only:
            continue
        color = tiled(find(folder, set_id, "Color"), copies, turn)
        save(to_srgb(evened(color, copies, flatten, target)), out / f"{name}_color.jpg")
        normal = tiled(find(folder, set_id, "NormalGL"), copies, turn)
        if turn:
            normal = turned_normals(normal)
        if name in SOFTER:
            tilt = normal * 2 - 1
            tilt[..., :2] *= SOFTER[name]
            normal = (tilt / np.linalg.norm(tilt, axis=-1, keepdims=True) + 1) / 2
        save(normal, out / f"{name}_normal.jpg")
        rough = tiled(find(folder, set_id, "Roughness"), copies, turn, "L")
        ao_path = find(folder, set_id, "AmbientOcclusion")
        ao = tiled(ao_path, copies, turn, "L") if ao_path else np.ones_like(rough)
        save(packed(rough, rough_mean, ao, METAL.get(name, 0.0)), out / f"{name}_rough_ao.jpg")
    units(folder, out, only)
    for name, draw in DRAWN.items():
        if not only or name in only:
            draw(folder, out)


def main() -> None:
    args = [arg for arg in sys.argv[1:] if arg != "--fetch"]
    if not args:
        sys.exit(__doc__)
    folder = Path(args[0])
    folder.mkdir(parents=True, exist_ok=True)
    if "--fetch" in sys.argv:
        fetch(folder)
    bake(folder, Path(__file__).resolve().parent, set(args[1:]) or None)


if __name__ == "__main__":
    main()
