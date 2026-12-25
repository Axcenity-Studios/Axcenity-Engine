#!/usr/bin/env python3
"""Makes the floor plan's wall finishes (the sixteen looks of Paul's two
reference sheets: eight outside, eight inside). Nine are baked from
ambientCG's CC0 photo sets (see README.md); seven are drawn here (the
wallpapers, shingles, subway tile, wainscot panels and the concrete's form
joints and tie holes), so they're CC0 too.

For each finish it writes three 1024 x 1024 JPEGs:

  <name>_color.jpg     the finish as it looks (sRGB); a part's Color tints it,
                       so white leaves it as pictured
  <name>_normal.jpg    the OpenGL normal map
  <name>_rough_ao.jpg  roughness in red, ambient occlusion in green, and
                       metalness in blue (linear)

One copy of a map covers a part's TileSize: 8 units, 2.8 m. Each set is
repeated inside it a whole number of times (COPIES) so bricks, boards and
tiles come out about their real size, and the map still repeats seamlessly.

    python3 -I assets/finishes/bake.py --fetch <empty download folder>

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
}
# Sets that need their 2K maps (one copy across a map).
TWO_K = {set_id for set_id, copies, *_ in PHOTOS.values() if copies == 1}
# Metal finishes: their metalness.
METAL = {"metal_cladding": 0.9}


# Sets cut up for drawn finishes (their 2K maps): the bricks' faces.
CUT_FROM = {"brick": "Bricks101"}


def fetch(folder: Path) -> None:
    for set_id in [s for s, *_ in PHOTOS.values()] + list(CUT_FROM.values()):
        target = folder / set_id
        if target.exists():
            continue
        size = "2K" if set_id in TWO_K or set_id in CUT_FROM.values() else "1K"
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


def units(folder: Path, out: Path) -> None:
    """Writes `<name>_units.json` for each of UNITS: its bricks or stones
    found in its set's displacement map (as the colour map lays it), each
    a convex outline in units (8 to a copy of the map) across and up from
    the map's bottom left, so the wall's shapes stand where the picture
    draws them."""
    import json

    scale = 8.0 / SIZE
    for name, (over, smallest, boxes) in UNITS.items():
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


def bake(folder: Path, out: Path) -> None:
    for name, (set_id, copies, turn, flatten, target, rough_mean) in PHOTOS.items():
        color = tiled(find(folder, set_id, "Color"), copies, turn)
        save(to_srgb(evened(color, copies, flatten, target)), out / f"{name}_color.jpg")
        normal = tiled(find(folder, set_id, "NormalGL"), copies, turn)
        if turn:
            normal = turned_normals(normal)
        save(normal, out / f"{name}_normal.jpg")
        rough = tiled(find(folder, set_id, "Roughness"), copies, turn, "L")
        ao_path = find(folder, set_id, "AmbientOcclusion")
        ao = tiled(ao_path, copies, turn, "L") if ao_path else np.ones_like(rough)
        save(packed(rough, rough_mean, ao, METAL.get(name, 0.0)), out / f"{name}_rough_ao.jpg")
    units(folder, out)
    standard_brick(folder, out)
    concrete_marks(out)
    lap_lines(out)
    shingles(out)
    subway_tile(out)
    floral_wallpaper(out)
    geometric_wallpaper(out)
    wainscoting(out)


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
