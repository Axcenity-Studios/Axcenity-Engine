#!/usr/bin/env python3
"""Bakes the Tree Studio's bark and leaf maps in this folder.

    python3 assets/trees/textures/bake.py <folder of ambientCG 4K sets> [bark] [leaves] [needles]

The folder holds ambientCG's CC0 4K JPG downloads, each in its own
`<Set>_4K-JPG/` folder (Bark001, Bark003, Bark013, Bark014, Bark016,
LeafSet024, LeafSet030), anywhere below it. Needs numpy and Pillow only.

What it makes (see README.md for the table):

- Bark: each set's colour, normal (OpenGL) and an ORM map (glTF's packing:
  red ambient occlusion, green roughness, blue metalness 0) at 2048 texels,
  the colour calibrated to measured bark albedo (dark, low saturation).
- Leaf sprays: 2048² atlases of eight tall cells (four across, two down),
  each a twig with its leaves at their real size, stem at the bottom middle
  (`SPRAY_CELLS` in recipe.rs). Broad leaves are cut from LeafSet024's
  scans, autumn leaves from LeafSet030's, needles are drawn. Each leaf is
  turned and tilted in 3D, so its normals lean as a real spray's do, and
  leaves shade the ones under them (the ORM's red). Colours are calibrated
  to measured leaf albedo (a summer leaf is about sRGB 80, 96, 40 on
  average, far darker and yellower than a backlit scan).
- A grey "paint" copy of each spray atlas for the any-colour looks.

The same inputs give the same files (every random choice is seeded).
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parent
# Drawn at twice the size and averaged down, for clean edges.
SUPER = 2
ATLAS = 2048
COLUMNS, ROWS = 4, 2
CELL_W, CELL_H = ATLAS // COLUMNS, ATLAS // ROWS


# ---------------------------------------------------------------- helpers


def find_set(root: Path, name: str) -> Path:
    for folder in root.rglob(f"{name}_4K-JPG"):
        if folder.is_dir():
            return folder
    sys.exit(f"no {name}_4K-JPG folder under {root}")


def load(path: Path, mode: str) -> np.ndarray:
    return np.asarray(Image.open(path).convert(mode), dtype=np.float32) / 255.0


def to_linear(c: np.ndarray) -> np.ndarray:
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c: np.ndarray) -> np.ndarray:
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def srgb8(rgb) -> np.ndarray:
    return to_linear(np.array(rgb, dtype=np.float32) / 255.0)


def luminance(c: np.ndarray) -> np.ndarray:
    return c[..., 0] * 0.2126 + c[..., 1] * 0.7152 + c[..., 2] * 0.0722


def resize(img: np.ndarray, size) -> np.ndarray:
    """`img` (H, W[, C], 0 to 1) resized to `size` (W, H) with Lanczos."""
    if img.ndim == 2:
        return np.asarray(
            Image.fromarray(img.astype(np.float32), "F").resize(size, Image.LANCZOS),
            dtype=np.float32,
        )
    return np.stack([resize(img[..., i], size) for i in range(img.shape[2])], -1)


def box_down(img: np.ndarray, k: int) -> np.ndarray:
    h, w = img.shape[:2]
    shape = (h // k, k, w // k, k) + img.shape[2:]
    return img[: h // k * k, : w // k * k].reshape(shape).mean(axis=(1, 3))


def blur(img: np.ndarray, radius: int) -> np.ndarray:
    """Three box blurs: about a Gaussian of `radius`."""
    out = img.astype(np.float32)
    for _ in range(3):
        for axis in (0, 1):
            pad = [(0, 0)] * out.ndim
            pad[axis] = (radius + 1, radius)
            c = np.cumsum(np.pad(out, pad, mode="edge"), axis=axis)
            n = out.shape[axis]
            hi = np.take(c, np.arange(2 * radius + 1, 2 * radius + 1 + n), axis=axis)
            lo = np.take(c, np.arange(0, n), axis=axis)
            out = (hi - lo) / (2 * radius + 1)
    return out


def bilinear(img: np.ndarray, x: np.ndarray, y: np.ndarray) -> np.ndarray:
    """`img` read at pixel coordinates (`x` across, `y` down); 0 outside."""
    h, w = img.shape[:2]
    x0 = np.floor(x).astype(np.int64)
    y0 = np.floor(y).astype(np.int64)
    fx, fy = x - x0, y - y0
    out = 0.0
    for dy, wy in ((0, 1 - fy), (1, fy)):
        for dx, wx in ((0, 1 - fx), (1, fx)):
            xi, yi = x0 + dx, y0 + dy
            ok = (xi >= 0) & (xi < w) & (yi >= 0) & (yi < h)
            v = img[np.clip(yi, 0, h - 1), np.clip(xi, 0, w - 1)]
            wgt = (wx * wy * ok).astype(np.float32)
            out = out + (v * wgt[..., None] if img.ndim == 3 else v * wgt)
    return out


def pull_push(rgb: np.ndarray, alpha: np.ndarray) -> np.ndarray:
    """`rgb` with its clear pixels filled from the nearest covered colours,
    so filtering and mip maps never blend in a fringe."""
    levels = [(rgb * alpha[..., None], alpha)]
    while min(levels[-1][1].shape) > 4:
        c, a = levels[-1]
        h, w = a.shape
        h2, w2 = h // 2 * 2, w // 2 * 2
        levels.append((box_down(c[:h2, :w2], 2), box_down(a[:h2, :w2], 2)))
    c, a = levels[-1]
    filled = c / np.maximum(a, 1e-6)[..., None]
    for c, a in reversed(levels[:-1]):
        h, w = a.shape
        up = np.repeat(np.repeat(filled, 2, 0), 2, 1)
        up = np.pad(up, ((0, h - up.shape[0]), (0, w - up.shape[1]), (0, 0)), mode="edge")
        own = c / np.maximum(a, 1e-6)[..., None]
        k = np.clip(a * 4.0, 0.0, 1.0)[..., None]
        filled = own * k + up * (1 - k)
    return filled


def save_rgb(path: Path, rgb: np.ndarray, quality=90):
    data = (np.clip(rgb, 0, 1) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(data, "RGB").save(path, quality=quality, optimize=True)
    print("wrote", path.name, data.shape[1], "x", data.shape[0])


def save_rgba(path: Path, rgb: np.ndarray, alpha: np.ndarray):
    data = np.concatenate([rgb, alpha[..., None]], -1)
    data = (np.clip(data, 0, 1) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(data, "RGBA").save(path, optimize=True)
    print("wrote", path.name, data.shape[1], "x", data.shape[0])


# ---------------------------------------------------------------- bark

# Measured bark albedo is about 0.05 to 0.2 linear (sRGB 60 to 120):
# scans are often exposed brighter. Each set's average is moved to its
# target here, its own light and dark kept.
BARKS = [
    # (set, file stem, target average sRGB, roughness range, saturation,
    # normal strength: the scans' normals are shallow for bark seen close)
    ("Bark001", "bark_oak", (92, 86, 78), (0.72, 0.95), 0.75, 2.2),
    ("Bark014", "bark_pine", (96, 70, 54), (0.7, 0.95), 0.9, 2.0),
    # (the birch near white, as in soft light: grey, it read as wood
    # grain beside the reference, 2026-12-29)
    ("Bark013", "bark_birch", (208, 205, 196), (0.55, 0.85), 0.2, 1.6),
    ("Bark016", "bark_mossy", (78, 80, 58), (0.75, 0.98), 0.85, 2.0),
    ("Bark003", "bark_smooth", (120, 112, 98), (0.6, 0.85), 0.6, 1.0),
]
# Each bark's once-a-copy features evened out in all three maps
# (`scripts/tile_evening.py`): (width in texels, share of broad light and
# dark kept, how far the detail's contrast is drawn to its average).
# Tiled up a trunk, the scans' darker patches and, on the smooth bark, its
# few broad curved ridges came back in every copy (2026-12-26). The oak's
# deep fissures keep more of their contrast, and every bark's darkest
# twentieth (its deepest cracks) keeps its own colour (BARK_CRACKS):
# evened, they turned a hazy grey.
BARK_CRACKS = 0.05
BARK_EVEN = {
    "bark_oak": (64.0, 0.35, 0.3),
    "bark_pine": (64.0, 0.35, 0.5),
    "bark_birch": (64.0, 0.35, 0.5),
    "bark_mossy": (64.0, 0.35, 0.5),
    "bark_smooth": (24.0, 0.25, 0.8),
}


def birch_marks(color, normal, ao):
    """A silver birch's dark marks on its white bark: short horizontal
    dashes (lenticels), a few cm long, and a few bigger, ragged dark
    patches, drawn across the picture's width (round the trunk) and
    wrapped at its edges so it still tiles."""
    h, w = color.shape[:2]
    rng = np.random.default_rng(13)
    dark = np.zeros((h, w), np.float32)
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)

    def blot(cx, cy, rx, ry, strength, rough_edge):
        # Its box, wrapped: distances measured the short way round.
        dx = (xx - cx + w / 2) % w - w / 2
        dy = (yy - cy + h / 2) % h - h / 2
        box = (np.abs(dx) < rx * 1.6) & (np.abs(dy) < ry * 1.6)
        d = np.sqrt((dx[box] / rx) ** 2 + (dy[box] / ry) ** 2)
        edge = 1 + rough_edge * (rng.random(d.shape) - 0.5)
        v = np.clip((edge - d) * 8, 0, 1) * strength
        dark[box] = np.maximum(dark[box], v)

    # (the picture covers about 0.9 m round the trunk and 1.75 m along it)
    for _ in range(55):
        blot(rng.uniform(0, w), rng.uniform(0, h), rng.uniform(30, 140),
             rng.uniform(5, 13), rng.uniform(0.8, 1.0), 0.5)
    for _ in range(7):
        cx, cy = rng.uniform(0, w), rng.uniform(0, h)
        rx, ry = rng.uniform(90, 220), rng.uniform(25, 60)
        for _ in range(9):
            blot(cx + rng.normal(0, rx * 0.5), cy + rng.normal(0, ry * 0.5),
                 rx * rng.uniform(0.25, 0.6), ry * rng.uniform(0.3, 0.8), rng.uniform(0.85, 1.0), 0.8)
    # Where twigs were shed: black diamonds and eyes, wider than tall,
    # their points round the trunk (2026-12-29 review).
    for _ in range(5):
        cx, cy = rng.uniform(0, w), rng.uniform(0, h)
        rx, ry = rng.uniform(90, 170), rng.uniform(35, 70)
        dx = (xx - cx + w / 2) % w - w / 2
        dy = (yy - cy + h / 2) % h - h / 2
        d = np.abs(dx) / rx + (dy / ry) ** 2
        rim = np.clip((1 - d) * 6, 0, 1)
        # (an eye: a paler middle inside its dark rim)
        eye = np.clip((0.35 - d) * 6, 0, 1) * rng.uniform(0.0, 0.5)
        dark = np.maximum(dark, rim - eye)
    dark = blur(dark, 2)
    # Near black, a little warm: sRGB about 40, 36, 32.
    ink = srgb8((40, 36, 32))
    color = color * (1 - dark[..., None]) + ink * dark[..., None]
    # The marks are rough cracks, sunk a little into the paper.
    ao = ao * (1 - 0.3 * dark)
    gy, gx = np.gradient(dark)
    n = normal * 2 - 1
    n[..., 0] -= gx * 6
    n[..., 1] += gy * 6
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-5)
    return color, n * 0.5 + 0.5, ao


def bake_bark(root: Path, only=None):
    sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts"))
    import tile_evening

    for name, stem, target, rough, saturation, strength in BARKS:
        if only and stem not in only:
            continue
        folder = find_set(root, name)
        prefix = folder / f"{name}_4K-JPG_"
        color = to_linear(load(Path(f"{prefix}Color.jpg"), "RGB"))
        h, w = color.shape[:2]
        size = (2048, 2048 * h // w) if w <= h else (2048 * w // h, 2048)
        if w > h:
            size = (2048, 2048)
        color = resize(color, size)
        normal = resize(load(Path(f"{prefix}NormalGL.jpg"), "RGB"), size) * 2 - 1
        normal[..., :2] *= strength
        normal /= np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-5)
        normal = normal * 0.5 + 0.5
        roughness = resize(load(Path(f"{prefix}Roughness.jpg"), "L"), size)
        height = resize(load(Path(f"{prefix}Displacement.jpg"), "L"), size)
        ao_file = Path(f"{prefix}AmbientOcclusion.jpg")
        if ao_file.exists():
            ao = resize(load(ao_file, "L"), size)
        else:
            # Cavities from the height map: below its local average.
            local = blur(height, 24)
            ao = np.clip(1.0 - (local - height) * 2.5, 0.35, 1.0)
        # Calibrated colour: the average moved to the target, saturation
        # pulled toward grey, the cavities darker.
        lum = luminance(color)[..., None]
        color = lum + (color - lum) * saturation
        mean = color.reshape(-1, 3).mean(0)
        color = color * (srgb8(target) / np.maximum(mean, 1e-4))
        color = color * (0.6 + 0.4 * ao[..., None])
        mean_after = color.reshape(-1, 3).mean(0)
        color = color * (srgb8(target) / np.maximum(mean_after, 1e-4))
        lo, hi = rough
        r = lo + (hi - lo) * (roughness - roughness.min()) / max(np.ptp(roughness), 1e-4)
        # Deep cracks are rougher still (and darker, above).
        r = np.clip(r + (1 - ao) * 0.1, 0, 1)
        sigma, keep, power = BARK_EVEN[stem]
        color = tile_evening.even_color(to_srgb(color), sigma, keep, power, BARK_CRACKS)
        normal = tile_evening.even_normal(normal, sigma, keep, power)
        ao = tile_evening.even_channel(ao, sigma, keep, power)
        if stem == "bark_birch":
            # After the evening, which would draw the marks' contrast
            # toward the bark's average.
            linear, normal, ao = birch_marks(to_linear(color), normal, ao)
            color = to_srgb(linear)
        orm = np.stack([ao, r, np.zeros_like(r)], -1)
        save_rgb(OUT / f"{stem}_color.jpg", color, 90)
        save_rgb(OUT / f"{stem}_normal.jpg", normal, 92)
        save_rgb(OUT / f"{stem}_orm.jpg", orm, 88)


# ---------------------------------------------------------------- leaves


class Leaf:
    """One leaf cut from a scan: its maps (linear colour, normal as a
    vector, roughness, height, alpha), the base of its stalk and the way
    to its tip, in its own pixels."""

    def __init__(self, color, normal, rough, height, alpha, base, tip):
        self.color, self.normal, self.rough = color, normal, rough
        self.height, self.alpha = height, alpha
        self.base = np.array(base, np.float32)
        tip = np.array(tip, np.float32)
        d = tip - self.base
        self.length = float(np.linalg.norm(d))
        self.along = d / self.length
        self.across = np.array([-self.along[1], self.along[0]], np.float32)
        a = alpha > 0.5
        self.mean = color[a].mean(0)


def cut_leaves(folder: Path, name: str, grid, stem_right: bool) -> list[Leaf]:
    prefix = folder / f"{name}_4K-JPG_"
    scale = 0.5  # 2K is plenty: a leaf is drawn about 300 pixels long.
    color = to_linear(load(Path(f"{prefix}Color.jpg"), "RGB"))
    size = (int(color.shape[1] * scale), int(color.shape[0] * scale))
    color = resize(color, size)
    normal = resize(load(Path(f"{prefix}NormalGL.jpg"), "RGB"), size) * 2 - 1
    rough = resize(load(Path(f"{prefix}Roughness.jpg"), "L"), size)
    height = resize(load(Path(f"{prefix}Displacement.jpg"), "L"), size)
    alpha = np.clip(resize(load(Path(f"{prefix}Opacity.jpg"), "L"), size), 0, 1)
    h, w = alpha.shape
    leaves = []
    for cell in grid:
        x0, y0, x1, y1 = (int(cell[0] * w), int(cell[1] * h), int(cell[2] * w), int(cell[3] * h))
        a = alpha[y0:y1, x0:x1]
        ys, xs = np.nonzero(a > 0.5)
        if len(xs) < 100:
            continue
        bx0, bx1 = max(xs.min() - 4, 0), min(xs.max() + 5, a.shape[1])
        by0, by1 = max(ys.min() - 4, 0), min(ys.max() + 5, a.shape[0])
        sl = (slice(y0 + by0, y0 + by1), slice(x0 + bx0, x0 + bx1))
        a = alpha[sl]
        ys, xs = np.nonzero(a > 0.5)
        if stem_right:
            # The stalk's end is the rightmost covered pixels.
            right = xs.max()
            base = (right, ys[xs >= right - 2].mean())
            left = xs.min()
            tip = (left, ys[xs <= left + 2].mean())
        else:
            bottom = ys.max()
            base = (xs[ys >= bottom - 2].mean(), bottom)
            top = ys.min()
            tip = (xs[ys <= top + 2].mean(), top)
        leaves.append(Leaf(color[sl], normal[sl], rough[sl], height[sl], a, base, tip))
    return leaves


class Canvas:
    """One cell being drawn, at `SUPER` times its size: linear colour, the
    normal as a vector, roughness, occlusion and alpha."""

    def __init__(self, w, h):
        self.w, self.h = w, h
        self.color = np.zeros((h, w, 3), np.float32)
        self.normal = np.zeros((h, w, 3), np.float32)
        self.normal[..., 2] = 1
        self.rough = np.full((h, w), 0.5, np.float32)
        self.ao = np.ones((h, w), np.float32)
        self.alpha = np.zeros((h, w), np.float32)

    def shade_under(self, cover: np.ndarray, box, strength: float, offset=(3, 5)):
        """Darkens what's already drawn under a new piece's shadow (`cover`
        in `box`), cast a little down and to the side, softly."""
        x0, y0, x1, y1 = box
        pad = 12 * SUPER
        X0, Y0 = max(x0 - pad, 0), max(y0 - pad, 0)
        X1, Y1 = min(x1 + pad, self.w), min(y1 + pad, self.h)
        big = np.zeros((Y1 - Y0, X1 - X0), np.float32)
        big[y0 - Y0 : y1 - Y0, x0 - X0 : x1 - X0] = cover
        ox, oy = offset[0] * SUPER, offset[1] * SUPER
        big = np.roll(np.roll(big, oy, 0), ox, 1)
        shadow = blur(big, 5 * SUPER) * strength
        self.ao[Y0:Y1, X0:X1] *= 1 - shadow * self.alpha[Y0:Y1, X0:X1]

    def put(self, box, cover, color, normal, rough, ao):
        x0, y0, x1, y1 = box
        a = cover[..., None]
        for target, value in ((self.color, color), (self.normal, normal)):
            region = target[y0:y1, x0:x1]
            region[:] = region * (1 - a) + value * a
        for target, value in ((self.rough, rough), (self.ao, ao)):
            region = target[y0:y1, x0:x1]
            region[:] = region * (1 - cover) + value * cover
        region = self.alpha[y0:y1, x0:x1]
        region[:] = region + cover * (1 - region)


def frame(d):
    """The way along `d` (pixel coordinates, y down) and across it (to its
    right, seen pointing up)."""
    d = np.asarray(d, np.float32)
    d = d / np.linalg.norm(d)
    return d, np.array([-d[1], d[0]], np.float32)


def up_frame(v):
    """A pixel-space direction (y down) as a vector with y up."""
    return np.array([v[0], -v[1], 0.0], np.float32)


def draw_leaf(canvas: Canvas, leaf: Leaf, base, direction, length, roll, pitch,
              fold, tint, mirror, shade=0.4):
    """`leaf` drawn with its stalk at `base`, toward `direction`, `length`
    pixels long, turned `roll` radians round its midrib and `pitch` toward
    or away from the viewer, folded by `fold` across, its colour times
    `tint` (linear RGB)."""
    D, A = frame(direction)
    s_len = length / leaf.length * math.cos(pitch)
    s_wid = length / leaf.length * math.cos(roll)
    # The leaf's box on the canvas.
    corners = []
    ys, xs = np.nonzero(leaf.alpha > 0.1)
    for sx, sy in ((xs.min(), ys.min()), (xs.max(), ys.min()), (xs.min(), ys.max()), (xs.max(), ys.max())):
        rel = np.array([sx, sy], np.float32) - leaf.base
        v, u = rel @ leaf.along, rel @ leaf.across
        if mirror:
            u = -u
        corners.append(base + D * v * s_len + A * u * s_wid)
    corners = np.array(corners)
    x0 = int(max(math.floor(corners[:, 0].min()) - 2, 0))
    y0 = int(max(math.floor(corners[:, 1].min()) - 2, 0))
    x1 = int(min(math.ceil(corners[:, 0].max()) + 3, canvas.w))
    y1 = int(min(math.ceil(corners[:, 1].max()) + 3, canvas.h))
    if x1 <= x0 or y1 <= y0:
        return
    py, px = np.mgrid[y0:y1, x0:x1].astype(np.float32)
    rx, ry = px - base[0], py - base[1]
    v = (rx * D[0] + ry * D[1]) / s_len
    u = (rx * A[0] + ry * A[1]) / s_wid
    if mirror:
        u = -u
    sx = leaf.base[0] + v * leaf.along[0] + u * leaf.across[0]
    sy = leaf.base[1] + v * leaf.along[1] + u * leaf.across[1]
    cover = np.clip(bilinear(leaf.alpha, sx, sy), 0, 1)
    if cover.max() <= 0:
        return
    color = bilinear(leaf.color, sx, sy) * tint
    n = bilinear(leaf.normal, sx, sy)
    rough = bilinear(leaf.rough, sx, sy)
    height = bilinear(leaf.height, sx, sy)
    # The source normal in the leaf's own frame: across, along, out.
    src_across = up_frame(leaf.across)
    src_along = up_frame(leaf.along)
    nu = n[..., 0] * src_across[0] + n[..., 1] * src_across[1]
    nv = n[..., 0] * src_along[0] + n[..., 1] * src_along[1]
    nz = n[..., 2]
    if mirror:
        nu = -nu
    # Folded along the midrib (the halves turn up), then the whole leaf
    # rolled and pitched.
    half = np.clip(u / (leaf.length * 0.3), -1, 1)
    turn = roll + fold * half
    c, s = np.cos(turn), np.sin(turn)
    nu, nz = nu * c + nz * s, -nu * s + nz * c
    c, s = math.cos(pitch), math.sin(pitch)
    nv, nz = nv * c + nz * s, -nv * s + nz * c
    out_a, out_d = up_frame(A), up_frame(D)
    normal = (nu[..., None] * out_a + nv[..., None] * out_d)
    normal[..., 2] += nz
    normal /= np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-5)
    # Its own relief's shade (veins and dents), a little.
    local = blur(height, 4 * SUPER)
    ao = np.clip(1.0 - (local - height) * 1.5, 0.75, 1.0)
    # Leaves facing away from the light above are a little darker.
    color = color * (0.85 + 0.15 * np.clip(normal[..., 1] * 0.5 + 0.5, 0, 1))[..., None]
    canvas.shade_under(cover, (x0, y0, x1, y1), shade)
    canvas.put((x0, y0, x1, y1), cover, color, normal, rough, ao)


def draw_stalk(canvas: Canvas, points, widths, color, rough=0.7):
    """A tapering round stalk through `points` (pixels), `widths` wide at
    each, drawn as a tube (its normals turn across it)."""
    points = np.asarray(points, np.float32)
    for i in range(len(points) - 1):
        a, b = points[i], points[i + 1]
        wa, wb = widths[i], widths[i + 1]
        pad = max(wa, wb) + 2
        x0 = int(max(min(a[0], b[0]) - pad, 0))
        y0 = int(max(min(a[1], b[1]) - pad, 0))
        x1 = int(min(max(a[0], b[0]) + pad + 1, canvas.w))
        y1 = int(min(max(a[1], b[1]) + pad + 1, canvas.h))
        if x1 <= x0 or y1 <= y0:
            continue
        py, px = np.mgrid[y0:y1, x0:x1].astype(np.float32)
        d = b - a
        ll = max(float(d @ d), 1e-6)
        t = np.clip(((px - a[0]) * d[0] + (py - a[1]) * d[1]) / ll, 0, 1)
        cx, cy = a[0] + d[0] * t, a[1] + d[1] * t
        dx, dy = px - cx, py - cy
        dist = np.sqrt(dx * dx + dy * dy)
        half = (wa + (wb - wa) * t) * 0.5
        cover = np.clip(half - dist + 0.5, 0, 1)
        if cover.max() <= 0:
            continue
        across = np.clip(dist / np.maximum(half, 0.5), 0, 1)
        side = np.sign(dx * (-d[1]) + dy * d[0])
        _, A = frame(d)
        a3 = up_frame(A)
        k = (across * side)[..., None]
        normal = a3 * k
        normal[..., 2] = np.sqrt(np.clip(1 - k[..., 0] ** 2, 0.05, 1))
        shade = (0.7 + 0.3 * np.sqrt(np.clip(1 - across ** 2, 0, 1)))[..., None]
        col = np.asarray(color, np.float32) * shade
        canvas.put((x0, y0, x1, y1), cover, col, normal, np.full_like(cover, rough), np.ones_like(cover))


def curve(start, direction, length, bend, steps, rng, wander=0.04):
    """Points along a gently curving stalk from `start`."""
    pts = [np.array(start, np.float32)]
    d = np.array(direction, np.float32)
    d /= np.linalg.norm(d)
    step = length / steps
    for _ in range(steps):
        ang = bend / steps + rng.normal(0, wander)
        c, s = math.cos(ang), math.sin(ang)
        d = np.array([d[0] * c - d[1] * s, d[0] * s + d[1] * c], np.float32)
        pts.append(pts[-1] + d * step)
    return np.array(pts)


def along_polyline(points, t):
    """The point and direction a share `t` along `points`."""
    seg = np.linalg.norm(np.diff(points, axis=0), axis=1)
    total = seg.sum()
    goal = t * total
    acc = 0.0
    for i, s in enumerate(seg):
        if acc + s >= goal or i == len(seg) - 1:
            f = (goal - acc) / max(s, 1e-6)
            p = points[i] + (points[i + 1] - points[i]) * f
            d = points[i + 1] - points[i]
            return p, d / max(np.linalg.norm(d), 1e-6)
        acc += s
    return points[-1], points[-1] - points[-2]


def rotate(d, angle):
    c, s = math.cos(angle), math.sin(angle)
    return np.array([d[0] * c - d[1] * s, d[0] * s + d[1] * c], np.float32)


def leaf_tint(leaf: Leaf, target, rng, spread):
    """How to multiply `leaf`'s colour so its average is `target` (linear),
    varied a little leaf by leaf (a few younger and yellower, a few darker)."""
    value = rng.uniform(1 - spread, 1 + spread)
    yellow = rng.uniform(-0.12, 0.18)
    t = np.array(target, np.float32) * value
    t = t * np.array([1 + yellow, 1 + yellow * 0.4, 1 - yellow * 0.5], np.float32)
    return t / np.maximum(leaf.mean, 1e-4)


def flatten_scan(leaves: list[Leaf], saturation: float):
    """Pulls each scan's colours toward their own grey a little (scans are
    lit through, so their colour is stronger than a leaf seen by day)."""
    for leaf in leaves:
        lum = luminance(leaf.color)[..., None]
        leaf.color = lum + (leaf.color - lum) * saturation
        a = leaf.alpha > 0.5
        leaf.mean = leaf.color[a].mean(0)


def broad_spray(canvas: Canvas, leaves, rng, target, *, count, leaf_len, width_scale=1.0,
                angle=(35, 65), droop=0.0, stem_color=(0.06, 0.045, 0.025), side_shoots=1,
                stalk_len=(0.08, 0.16), stem_len=0.82, young=1.0, stem_width=(7.0, 2.0)):
    """A twig with `count` alternate leaves (each about `leaf_len` of the
    cell's height) and a few side shoots: a broadleaf's spray. Above 1,
    `young` makes the leaves toward each shoot's tip that much lighter and
    yellower (the young leaves, in the sun), and those at its foot a little
    deeper and cooler, the shoot's average kept."""
    w, h = canvas.w, canvas.h
    base = np.array([w * 0.5, h - 2 * SUPER], np.float32)
    lean = rng.normal(0, 0.12)
    stem = curve(base, rotate(np.array([0, -1.0]), lean), h * stem_len, rng.normal(0, 0.35) + droop, 24, rng)
    stem_w = np.linspace(*stem_width, len(stem)) * SUPER
    shoots = [(stem, stem_w, count)]
    for k in range(side_shoots):
        t = rng.uniform(0.25, 0.55)
        p, d = along_polyline(stem, t)
        side = 1 if (k + rng.integers(2)) % 2 else -1
        sd = rotate(d, side * math.radians(rng.uniform(30, 50)))
        length = h * rng.uniform(0.3, 0.42)
        pts = curve(p, sd, length, -side * rng.uniform(0.1, 0.4), 12, rng)
        side_width = (stem_width[0] * 4.0 / 7.0, stem_width[1] * 0.75)
        shoots.append((pts, np.linspace(*side_width, len(pts)) * SUPER, max(count // 3, 3)))
    pieces = []  # (depth, kind, args): stalks first, then leaves by depth
    for pts, widths, n in shoots:
        draw_stalk(canvas, pts, widths, stem_color)
        for i in range(n):
            t = 0.12 + 0.86 * (i + rng.uniform(-0.25, 0.25)) / max(n - 1, 1)
            t = float(np.clip(t, 0.06, 1.0))
            p, d = along_polyline(pts, t)
            side = 1 if i % 2 else -1
            if i == n - 1:
                ang = rng.normal(0, 0.15)  # the tip's leaf carries on
            else:
                ang = side * math.radians(rng.uniform(*angle))
            ld = rotate(d, ang)
            # Leaves are smallest at a twig's foot and near its tip.
            size = leaf_len * h * (0.65 + 0.45 * math.sin(math.pi * min(t * 1.1, 1.0))) * rng.uniform(0.85, 1.12)
            if pts is not stem:
                size *= 0.8
            stalk = size * rng.uniform(*stalk_len)
            pieces.append((rng.uniform(), p, ld, size, stalk, side, t))
    pieces.sort(key=lambda x: x[0])
    young_tint = np.array([1.12, 1.1, 0.85], np.float32) * young
    old_tint = np.array([0.94, 0.97, 1.04], np.float32) / max(young, 1.0) ** 0.5
    for depth, p, ld, size, stalk, side, t in pieces:
        shift = 1.0 if young <= 1.0 else old_tint + (young_tint - old_tint) * (t ** 1.5)
        leaf = leaves[rng.integers(len(leaves))]
        end = p + ld * stalk
        draw_stalk(canvas, [p, end], [1.8 * SUPER, 1.2 * SUPER], stem_color)
        roll = rng.uniform(-0.8, 0.8)
        pitch = rng.uniform(-0.6, 0.5)
        draw_leaf(
            canvas, leaf, end, ld, size, roll, pitch, fold=rng.uniform(0.2, 0.5) * width_scale,
            tint=leaf_tint(leaf, target, rng, 0.18) * (0.82 + 0.18 * depth) * shift,
            mirror=bool(rng.integers(2)),
        )


def paired_shoot(canvas: Canvas, leaves, rng, target, *, pairs, leaf_len, angle=(30, 75),
                 stem_color=(0.16, 0.12, 0.09), young=1.3, alternate=0.05, bend=0.25,
                 side_shoot=False):
    """A shrub's shoot, 20 to 30 cm: `pairs` pairs of leaves along a thin
    stem, each pair a little off opposite (`alternate`, a share of the
    stem), uneven in size and tilt and a little folded, smaller toward the
    tip and a lighter, yellower green there (the young leaves), ending in
    a tip leaf; a short side shoot of its own if `side_shoot`. A whole
    shoot on one card, so a bush's crown is covered by a few hundred of
    them. Even pairs evenly spaced read as a fern (2026-12-29 review)."""
    w, h = canvas.w, canvas.h
    base = np.array([w * 0.5, h - 2 * SUPER], np.float32)
    lean = rng.normal(0, 0.12)
    # (drawn shorter than the canvas so a leaning shoot stays on it; `fit`
    # scales it to its cell)
    stem = curve(base, rotate(np.array([0, -1.0]), lean), h * 0.6, rng.normal(0, bend), 24, rng)
    stems = [(stem, np.linspace(4.5, 1.5, len(stem)) * SUPER, int(pairs), 1.0)]
    if side_shoot:
        p, d = along_polyline(stem, rng.uniform(0.3, 0.5))
        side = 1 if rng.integers(2) else -1
        pts = curve(p, rotate(d, side * math.radians(rng.uniform(30, 45))), h * rng.uniform(0.2, 0.27),
                    -side * rng.uniform(0.1, 0.3), 12, rng)
        stems.append((pts, np.linspace(3.0, 1.2, len(pts)) * SUPER, 3, 0.8))
    young_tint = target * np.array([1.12, 1.12, 0.9], np.float32) * young
    pieces = []
    for pts, widths, n, scale in stems:
        draw_stalk(canvas, pts, widths, stem_color)
        for i in range(n):
            t0 = 0.12 + 0.82 * (i + rng.uniform(-0.2, 0.2)) / max(n - 1, 1)
            # Largest a third of the way up, small near the tip.
            size = leaf_len * h * scale * (1.0 - 0.5 * max(t0 - 0.3, 0.0) / 0.7)
            for side in (-1, 1):
                t = float(np.clip(t0 + side * alternate * rng.uniform(0.3, 1.0), 0.05, 0.97))
                p, d = along_polyline(pts, t)
                tint = target + (young_tint - target) * (t ** 1.5)
                ang = side * math.radians(rng.uniform(*angle))
                pieces.append((rng.uniform(), p, rotate(d, ang), size * rng.uniform(0.75, 1.2), tint))
        p, d = along_polyline(pts, 1.0)
        pieces.append((1.0, p, d, leaf_len * h * scale * 0.55, young_tint))
    pieces.sort(key=lambda x: x[0])
    for depth, p, ld, size, tint in pieces:
        leaf = leaves[rng.integers(len(leaves))]
        end = p + ld * size * 0.08
        draw_leaf(
            canvas, leaf, end, ld, size, rng.uniform(-0.9, 0.9), rng.uniform(-0.7, 0.5),
            fold=rng.uniform(0.3, 0.55),
            tint=leaf_tint(leaf, tint, rng, 0.12) * (0.85 + 0.15 * depth),
            mirror=bool(rng.integers(2)),
        )


def narrow_leaves(leaves: list[Leaf], width: float) -> list[Leaf]:
    """Copies of `leaves` squeezed across, for willow's long blades."""
    out = []
    for leaf in leaves:
        h, w = leaf.alpha.shape
        # Squeeze along the leaf's across direction by resampling.
        new_w = max(int(w * width), 8)
        def sq(img):
            return resize(img, (new_w, h))
        n = sq(leaf.normal)
        n[..., 0] /= width  # steeper across, as the blade is narrower
        n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-5)
        base = (leaf.base[0] * width, leaf.base[1])
        tip = (leaf.base[0] * width + leaf.along[0] * leaf.length * width, leaf.base[1] + leaf.along[1] * leaf.length)
        out.append(Leaf(sq(leaf.color), n, sq(leaf.rough), sq(leaf.height), np.clip(sq(leaf.alpha), 0, 1), base, tip))
    return out


def needle(canvas: Canvas, start, direction, length, width, color, tip_color, rng):
    """One needle: a thin tapering blade, its tip lighter."""
    end = start + direction * length
    mid = (start + end) / 2 + rotate(direction, math.pi / 2) * rng.normal(0, length * 0.03)
    pts = [start, mid, end]
    steps = 4
    col = np.asarray(color, np.float32)
    tip = np.asarray(tip_color, np.float32)
    for i in range(steps):
        a = pts[0] + (pts[2] - pts[0]) * (i / steps)
        b = pts[0] + (pts[2] - pts[0]) * ((i + 1) / steps)
        f = (i + 0.5) / steps
        draw_stalk(canvas, [a, b], [width * (1 - 0.35 * i / steps), width * (1 - 0.35 * (i + 1) / steps)],
                   col * (1 - f * 0.5) + tip * f * 0.5, rough=0.45)


def unit3(v):
    v = np.asarray(v, np.float64)
    return v / max(np.linalg.norm(v), 1e-9)


def curved_needle(canvas: Canvas, start, mid, end, width, color, tip_color, taper=0.35):
    """One needle through three points on the card, tapering by `taper` of
    its width, its tip lighter."""
    pts = [start, (start + mid) / 2, mid, (mid + end) / 2, end]
    for i in range(4):
        f = (i + 0.5) / 4
        draw_stalk(canvas, [pts[i], pts[i + 1]],
                   [width * (1 - taper * i / 4), width * (1 - taper * (i + 1) / 4)],
                   color * (1 - f * 0.5) + tip_color * f * 0.5, rough=0.45)


def pine_shoots(canvas: Canvas, rng, target, *, sides, needle_len, width, every, clumping):
    """Scots pine shoots built in 3D and seen from the side: a shoot from the
    card's foot with `sides` side shoots from a node part way up, each set
    all round with short needles pointing forward, a denser tuft at its tip;
    `clumping` is the share of needle pairs followed by a gap.
    The needles are `needle_len` of the main shoot: on a card about 40 cm
    high, 6 to 7 cm, as a Scots pine's are. Each shoot is a narrow bottle
    brush, so the card stays spiky in the smaller copies drawn farther
    away, where a wide fan of needles melted into a solid, leaf-shaped blob
    (2026-12-25 engine checks)."""
    w, h = canvas.w, canvas.h

    def shoot(start, direction, length, steps=10):
        pts = [np.asarray(start, np.float64)]
        d = unit3(direction)
        bend = unit3(np.cross(d, rng.normal(size=3))) * rng.normal(0, 0.025)
        for _ in range(steps):
            d = unit3(d + bend + [0, 0.02, 0])
            pts.append(pts[-1] + d * length / steps)
        return np.array(pts)

    def around(axis, tilt, azimuth):
        u = unit3(np.cross(axis, [0, 0, 1] + rng.normal(0, 0.1, 3)))
        v = np.cross(axis, u)
        return axis * math.cos(tilt) + (u * math.cos(azimuth) + v * math.sin(azimuth)) * math.sin(tilt)

    main = shoot([0, 0, 0], [rng.normal(0, 0.1), 1, rng.normal(0, 0.1)], 1.0)
    # (points, needle scale, bare share at its foot)
    shoots = [(main, 1.0, 0.15)]
    node = float(rng.uniform(0.35, 0.5))
    k = int(node * (len(main) - 1))
    axis = unit3(main[k + 1] - main[k])
    first = rng.uniform(0, 2 * math.pi)
    for i in range(sides):
        azimuth = first + 2 * math.pi * i / sides + rng.normal(0, 0.4)
        d = around(axis, math.radians(rng.uniform(32, 50)), azimuth) * [1.2, 1, 1]
        shoots.append((shoot(main[k], d, rng.uniform(0.6, 0.9) * (1 - node)), 0.85, 0.1))
    needles = []
    for pts, scale, bare in shoots:
        seg = np.linalg.norm(np.diff(pts, axis=0), axis=1)
        total = seg.sum()
        cum = np.concatenate([[0], np.cumsum(seg)])
        s = bare * total
        while s < total:
            i = min(int(np.searchsorted(cum, s)) - 1, len(seg) - 1)
            q = pts[i] + (pts[i + 1] - pts[i]) * (s - cum[i]) / max(seg[i], 1e-9)
            a = unit3(pts[i + 1] - pts[i])
            along = s / total
            for _ in range(2):
                d = around(a, math.radians(rng.uniform(20, 70) * (1 - 0.4 * along ** 3)),
                           rng.uniform(0, 2 * math.pi))
                length = needle_len * scale * rng.uniform(0.8, 1.15) * (0.75 + 0.25 * min(1, along * 3))
                bend = unit3(np.cross(d, [0, 0, 1]) + 1e-6) * rng.normal(0, 0.05)
                needles.append((q, q + d * length * 0.5 + bend * length, q + d * length + bend * length * 0.6))
            s += every * rng.uniform(0.7, 1.3)
            # In clumps with gaps between: a far copy's blurred picture
            # keeps a ragged, toothed edge instead of a smooth blade.
            if rng.uniform() < clumping:
                s += every * rng.uniform(3.0, 6.0)
        tip, a = pts[-1], unit3(pts[-1] - pts[-2])
        for _ in range(int(rng.integers(10, 16))):
            d = around(a, math.radians(rng.uniform(8, 38)), rng.uniform(0, 2 * math.pi))
            length = needle_len * scale * rng.uniform(0.6, 0.9)
            needles.append((tip - a * 0.01, tip + d * length * 0.5, tip + d * length))
    # Filling the card: the foot at the bottom middle, y down.
    every_point = np.array([q for n in needles for q in n] + [q for pts, *_ in shoots for q in pts])
    fill = min((h - 6) / max(every_point[:, 1].max(), 1e-6),
               (w * 0.5 - 4) / max(np.abs(every_point[:, 0]).max(), 1e-6))

    def px(q):
        return np.array([w * 0.5 + q[0] * fill, h - 2 - q[1] * fill], np.float32)

    for pts, *_ in shoots:
        draw_stalk(canvas, [px(q) for q in pts], np.linspace(1.6, 0.8, len(pts)) * width * h / 2600,
                   (0.11, 0.08, 0.04))
    green = np.asarray(target, np.float32)
    zs = np.array([n[2][2] for n in needles])
    lo, hi = zs.min(), zs.max()
    # Far to near, the far ones darker; each needle dark where it leaves
    # its shoot and light at its tip, so a tuft is dark inside with light
    # tips, as the photographs' (smooth, even needles read as a leaf).
    # And darker toward the card's foot, inside the crown, lighter toward
    # its tufted tips: a shade big enough to last into the far copies'
    # blurred pictures, where single needles are gone.
    top = max(max(n[2][1] for n in needles), 1e-6)
    for idx in np.argsort(zs):
        start, mid, end = needles[idx]
        v = rng.uniform(0.8, 1.15) * (0.35 + 0.65 * (zs[idx] - lo) / max(hi - lo, 1e-6))
        v *= 0.45 + 1.0 * min(max(end[1] / top, 0.0), 1.0) ** 1.3
        curved_needle(canvas, px(start), px(mid), px(end), h / 2600 * width * rng.uniform(0.85, 1.15),
                      green * v * 0.3, green * v * np.array([2.6, 2.6, 1.7]))


def long_pine_needles(canvas: Canvas, rng, target, *, fascicles, per, needle_len, width, splay, shoot,
                      tilt=(25, 60), taper=0.35, tip_needles=(8, 12)):
    """A white pine's shoot seen from the side: a straight shoot from the
    card's foot (`shoot` of the card) set with `fascicles` bundles of `per`
    long, straight, thin needles (`needle_len` of the card), each bundle
    leaving at `tilt` degrees and its needles splayed `splay` degrees, and a
    tuft of `tip_needles` at its tip; each needle narrows by `taper`.
    Single needles with sky between them right down to the shoot: in the
    smaller copies drawn farther away, where leaf coverage keeps the card's
    share (shader.wgsl `leaf_cutoff`), they thin to separate one-pixel
    lines, where the bottle brush's close-set needles melted into blunt
    fingers that read as oak or fern leaves (2026-12-26 review)."""
    w, h = canvas.w, canvas.h

    def around(axis, tilt, azimuth):
        u = unit3(np.cross(axis, [0, 0, 1] + rng.normal(0, 0.1, 3)))
        v = np.cross(axis, u)
        return axis * math.cos(tilt) + (u * math.cos(azimuth) + v * math.sin(azimuth)) * math.sin(tilt)

    axis = unit3([rng.normal(0, 0.08), 1, rng.normal(0, 0.08)])
    pts = [axis * shoot * t for t in np.linspace(0, 1, 8)]
    needles = []
    for f in range(fascicles):
        along = 0.3 + 0.7 * (f + rng.uniform(0, 1)) / fascicles
        base = axis * shoot * along
        # Lower bundles splay wider, those near the tip point forward.
        tilt_here = math.radians(rng.uniform(*tilt) * (1 - 0.55 * along**2))
        d = around(axis, tilt_here, rng.uniform(0, 2 * math.pi))
        length = needle_len * rng.uniform(0.85, 1.1)
        for _ in range(per):
            n = unit3(d + rng.normal(0, math.radians(splay), 3))
            sag = np.array([0, -1, 0]) * rng.uniform(0.0, 0.06)
            needles.append((base, base + n * length * 0.5 + sag * length * 0.3, base + n * length + sag * length))
    tip = pts[-1]
    for _ in range(int(rng.integers(*tip_needles))):
        n = around(axis, math.radians(rng.uniform(3, 22)), rng.uniform(0, 2 * math.pi))
        length = needle_len * rng.uniform(0.6, 0.9)
        needles.append((tip, tip + n * length * 0.5, tip + n * length))
    every_point = np.array([q for n in needles for q in n] + pts)
    fill = min((h - 6) / max(every_point[:, 1].max(), 1e-6),
               (w * 0.5 - 4) / max(np.abs(every_point[:, 0]).max(), 1e-6))

    def px(q):
        return np.array([w * 0.5 + q[0] * fill, h - 2 - q[1] * fill], np.float32)

    draw_stalk(canvas, [px(q) for q in pts], np.linspace(1.6, 0.9, len(pts)) * width * h / 2600,
               (0.11, 0.08, 0.04))
    green = np.asarray(target, np.float32)
    zs = np.array([n[2][2] for n in needles])
    lo, hi = zs.min(), zs.max()
    # Far to near, the far ones darker; each dark where it leaves the shoot
    # and light at its tip.
    for idx in np.argsort(zs):
        start, mid, end = needles[idx]
        v = rng.uniform(0.85, 1.15) * (0.45 + 0.55 * (zs[idx] - lo) / max(hi - lo, 1e-6))
        curved_needle(canvas, px(start), px(mid), px(end), h / 2600 * width * rng.uniform(0.85, 1.15),
                      green * v * 0.35, green * v * np.array([2.4, 2.4, 1.5]), taper)


def spruce_shoots(canvas: Canvas, rng, target, *, sides, needle_len):
    """A spruce shoot seen from above: a straight leading shoot from the
    card's foot and `sides` straight side shoots leaving it part way up, to
    either side in turn, each a narrow bottle brush of short stiff needles
    pointing forward (`needle_len` of the card's height), with sky between
    them, the last fifth this year's lighter growth. Straight fingers keep
    reading as needles from far off, where a branching spray read as a
    round, leafy clump (2026-12-25 review)."""
    w, h = canvas.w, canvas.h
    base = np.array([w * 0.5, h - 2 * SUPER], np.float32)
    up = rotate(np.array([0, -1.0]), rng.normal(0, 0.05))
    main_len = h * 0.92
    shoots = [(base, up, main_len, 1.0)]
    first = int(rng.integers(0, 2))
    for k in range(sides):
        t = 0.2 + 0.5 * (k + rng.uniform(0.2, 0.8)) / sides
        side = 1 if (k + first) % 2 else -1
        p = base + up * main_len * t
        d = rotate(up, side * math.radians(rng.uniform(24, 34)))
        shoots.append((p, d, main_len * (1 - t) * rng.uniform(0.75, 0.9), 0.85))
    green = np.array(target, np.float32)
    for p, d, length, scale in shoots:
        draw_stalk(canvas, [p, p + d * length], [3.0 * SUPER * scale, 1.2 * SUPER], (0.09, 0.06, 0.035))
    items = []
    for p, d, length, scale in shoots:
        n = int(length / (1.1 * SUPER))
        for i in range(n):
            t = (i + rng.uniform()) / n
            q = p + d * length * t
            nl = h * needle_len * scale * rng.uniform(0.75, 1.15) * (1.0 - 0.35 * t)
            for side in (-1, 1):
                angle = side * math.radians(rng.uniform(35, 60))
                items.append((rng.uniform(), q, rotate(d, angle), nl, t))
            # Needles on the top of the shoot, foreshortened.
            items.append((rng.uniform() + 1.0, q, rotate(d, rng.normal(0, 0.35)), nl * 0.45, t))
        # A bud tuft at the tip.
        tip = p + d * length
        for _ in range(6):
            items.append((rng.uniform() + 1.0, tip, rotate(d, rng.normal(0, 0.5)), h * 0.025, 1.0))
    items.sort(key=lambda x: x[0])
    for depth, q, nd, nl, t in items:
        v = rng.uniform(0.75, 1.15) * (0.85 + 0.15 * min(depth, 1.0))
        young = 1.0 + np.clip((t - 0.78) / 0.15, 0.0, 1.0) * np.array([0.6, 0.6, 0.45], np.float32)
        needle(canvas, q, nd, nl, rng.uniform(2.4, 3.0) * SUPER, green * v * young,
               green * v * young * np.array([1.2, 1.25, 1.2]), rng)


def fit(canvas: Canvas, cw: int, ch: int) -> Canvas:
    """`canvas` (drawn roomier than a cell) cut to what it covers, kept
    centred on the stem's foot at its bottom middle, and scaled to fit a
    `cw` × `ch` cell, its foot at the cell's bottom middle."""
    ys, xs = np.nonzero(canvas.alpha > 0.02)
    middle = canvas.w / 2
    half = max(middle - xs.min(), xs.max() + 1 - middle) + 2
    top = max(ys.min() - 2, 0)
    x0, x1 = int(max(middle - half, 0)), int(min(middle + half, canvas.w))
    crop_w, crop_h = x1 - x0, canvas.h - top
    scale = min(cw / crop_w, ch / crop_h)
    w, h = max(int(crop_w * scale), 1), max(int(crop_h * scale), 1)
    out = Canvas(cw, ch)
    ox, oy = (cw - w) // 2, ch - h
    sl = (slice(top, canvas.h), slice(x0, x1))
    out.color[oy:, ox : ox + w] = resize(canvas.color[sl], (w, h))
    out.normal[oy:, ox : ox + w] = resize(canvas.normal[sl], (w, h))
    out.rough[oy:, ox : ox + w] = resize(canvas.rough[sl], (w, h))
    out.ao[oy:, ox : ox + w] = resize(canvas.ao[sl], (w, h))
    out.alpha[oy:, ox : ox + w] = np.clip(resize(canvas.alpha[sl], (w, h)), 0, 1)
    return out


def finish(canvases, roughness_range):
    """The cells joined into the atlas, averaged down to its size: the
    colour (clear pixels filled), normal, ORM and alpha."""
    cw, ch = CELL_W * SUPER, CELL_H * SUPER
    color = np.zeros((ATLAS * SUPER, ATLAS * SUPER, 3), np.float32)
    normal = np.zeros_like(color)
    normal[..., 2] = 1
    rough = np.zeros(color.shape[:2], np.float32)
    ao = np.ones_like(rough)
    alpha = np.zeros_like(rough)
    for i, c in enumerate(canvases):
        x, y = (i % COLUMNS) * cw, (i // COLUMNS) * ch
        c = fit(c, cw, ch)
        color[y : y + ch, x : x + cw] = c.color
        normal[y : y + ch, x : x + cw] = c.normal
        rough[y : y + ch, x : x + cw] = c.rough
        ao[y : y + ch, x : x + cw] = c.ao
        alpha[y : y + ch, x : x + cw] = c.alpha
    lo, hi = roughness_range
    rough = lo + (hi - lo) * np.clip(rough, 0, 1)
    color = box_down(color * alpha[..., None], SUPER)
    normal = box_down(normal, SUPER)
    rough = box_down(rough * alpha, SUPER)
    ao = box_down(ao * alpha + (1 - alpha), SUPER)
    alpha = box_down(alpha, SUPER)
    covered = np.maximum(alpha, 1e-5)
    color = color / covered[..., None]
    rough = rough / covered
    color = pull_push(color, alpha)
    rough = pull_push(rough[..., None], alpha)[..., 0]
    normal /= np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-5)
    # Leaves are thin: what lies under them stays fairly lit.
    ao = np.clip(ao, 0.3, 1)
    orm = np.stack([ao, rough, np.zeros_like(rough)], -1)
    return color, normal * 0.5 + 0.5, orm, alpha


def write_atlas(stem: str, canvases, roughness_range, paint=False, paint_mean=0.88):
    color, normal, orm, alpha = finish(canvases, roughness_range)
    # Hard-ish alpha for the cut-out test, its edge kept soft for mips.
    alpha = np.clip((alpha - 0.5) * 2.5 + 0.5, 0, 1)
    save_rgba(OUT / f"{stem}.png", to_srgb(color), alpha)
    save_rgb(OUT / f"{stem}_normal.jpg", normal, 92)
    save_rgb(OUT / f"{stem}_orm.jpg", orm, 90)
    mean = color[alpha > 0.5].mean(0)
    print("   average sRGB", (to_srgb(mean) * 255).round().astype(int))
    if paint:
        lum = luminance(color)
        # Its average `paint_mean` of the colour it is painted: lower
        # leaves room above for light tips, which would clip at white.
        lum = lum / max(lum[alpha > 0.5].mean(), 1e-5) * paint_mean
        grey = to_srgb(np.repeat(np.clip(lum, 0, 1)[..., None], 3, -1) * 1.0)
        # The grey is a linear share: written as sRGB of it, as the colour
        # maps are read as sRGB.
        save_rgba(OUT / f"{stem}_paint.png", grey, alpha)


def cells(make, seed):
    rng = np.random.default_rng(seed)
    out = []
    for i in range(COLUMNS * ROWS):
        # Roomier than the cell: cut to fit afterwards (`fit`).
        c = Canvas(int(CELL_W * SUPER * 2.6), int(CELL_H * SUPER * 1.3))
        make(c, rng, i)
        out.append(c)
    return out


# Calibrated summer leaf albedo (linear): about sRGB (80, 96, 40).
SUMMER = srgb8((80, 96, 40))
# A birch's or poplar's lighter, yellower green.
LIGHT = srgb8((92, 106, 44))
# A willow's grey-green.
WILLOW = srgb8((92, 104, 62))
PINE = srgb8((72, 86, 46))
SPRUCE = srgb8((54, 72, 50))
# An oak's summer green.
OAK = srgb8((68, 90, 34))
# A maple's deeper, cooler green.
MAPLE = srgb8((70, 92, 38))


def bake_leaves(root: Path):
    grid = [
        (c / 3, r / 3, (c + 1) / 3, (r + 1) / 3) for r in range(3) for c in range(3)
    ]
    broad = cut_leaves(find_set(root, "LeafSet024"), "LeafSet024", grid, stem_right=False)
    flatten_scan(broad, 0.75)
    print(len(broad), "broad leaves")
    # The bottom row's leaves are chewed: used, but less often.
    broad_pick = broad[:6] * 3 + broad[6:]

    def broad_cell(target, pick=broad_pick, **kw):
        def make(c, rng, i):
            broad_spray(c, pick, rng, target, **kw)
        return make

    write_atlas(
        "leaves_broad_sprays",
        cells(broad_cell(SUMMER, count=11, leaf_len=0.23, side_shoots=1), 24),
        (0.38, 0.6),
        paint=True,
    )
    write_atlas(
        "leaves_small_sprays",
        cells(broad_cell(LIGHT, count=15, leaf_len=0.16, side_shoots=2, angle=(30, 55)), 25),
        (0.4, 0.62),
        paint=True,
    )
    narrow = narrow_leaves(broad, 0.32)
    write_atlas(
        "leaves_willow_sprays",
        cells(broad_cell(WILLOW, pick=narrow, count=16, leaf_len=0.2, angle=(15, 35), droop=0.2, side_shoots=0), 26),
        (0.45, 0.65),
        paint=True,
    )

    grid16 = [
        [0.011, 0.041, 0.249, 0.189], [0.255, 0.058, 0.498, 0.205], [0.513, 0.055, 0.744, 0.214],
        [0.753, 0.051, 0.987, 0.207], [0.013, 0.294, 0.252, 0.439], [0.258, 0.296, 0.500, 0.439],
        [0.500, 0.315, 0.752, 0.446], [0.748, 0.320, 0.998, 0.448], [0.021, 0.563, 0.239, 0.690],
        [0.248, 0.559, 0.497, 0.690], [0.502, 0.552, 0.750, 0.688], [0.764, 0.571, 0.978, 0.688],
        [0.017, 0.820, 0.231, 0.937], [0.279, 0.811, 0.477, 0.933], [0.511, 0.812, 0.748, 0.933],
        [0.753, 0.814, 0.990, 0.941],
    ]
    autumn = cut_leaves(find_set(root, "LeafSet030"), "LeafSet030", grid16, stem_right=True)
    print(len(autumn), "autumn leaves")

    def autumn_cell(c, rng, i):
        target = [srgb8((150, 82, 30)), srgb8((168, 118, 40)), srgb8((120, 58, 28))][i % 3]
        broad_spray(c, autumn, rng, target, count=10, leaf_len=0.24, side_shoots=1,
                    stem_color=(0.05, 0.035, 0.02))
    write_atlas("leaves_autumn_sprays", cells(autumn_cell, 30), (0.5, 0.75))

    bake_needles()


def bake_needles():
    # Top row a shoot with two or three side shoots, bottom row with one.
    def pine(c, rng, i):
        sides = int(rng.integers(3, 5)) if i < COLUMNS else 2
        pine_shoots(c, rng, PINE, sides=sides, needle_len=0.15, width=9, every=0.0026, clumping=0.3)
    write_atlas("needles_pine", cells(pine, 40), (0.3, 0.55), paint=True, paint_mean=0.6)
    # A longer shoot with fewer, wider-set bundles of three: 24 m off,
    # where the card is about 30 pixels tall (level 5 of its picture), the
    # old 18 close bundles converged into a solid wedge, and many wedges
    # into a pad with lobed edges; these keep a spiky shoot with fine tips.
    def long_pine(c, rng, i):
        long_pine_needles(c, rng, PINE, fascicles=16, per=3, needle_len=0.4, width=12, splay=14.0, shoot=0.6,
                          tilt=(35, 75), taper=0.15, tip_needles=(5, 7))
    write_atlas("needles_pine_long", cells(long_pine, 42), (0.3, 0.55), paint=True, paint_mean=0.6)
    def spruce(c, rng, i):
        spruce_shoots(c, rng, SPRUCE, sides=int(rng.integers(3, 5)), needle_len=0.058)
    write_atlas("needles_spruce", cells(spruce, 41), (0.35, 0.6), paint=True)


def bake_shrub(root: Path):
    """A field bush's leafy shoots: 5 to 8 uneven pairs of oval leaves
    (LeafSet024's) along each 20 to 30 cm shoot, in three kinds (straight,
    bent, with a side shoot) mixed (2026-12-29 reviews)."""
    grid = [
        (c / 3, r / 3, (c + 1) / 3, (r + 1) / 3) for r in range(3) for c in range(3)
    ]
    broad = cut_leaves(find_set(root, "LeafSet024"), "LeafSet024", grid, stem_right=False)
    flatten_scan(broad, 0.75)

    def shrub_cell(c, rng, i):
        # Three kinds mixed, each shoot its own shade of green.
        shade = SUMMER * np.array([rng.uniform(0.85, 1.1), rng.uniform(0.9, 1.08), rng.uniform(0.8, 1.1)],
                                  np.float32)
        kind = i % 3
        if kind == 0:
            paired_shoot(c, broad[:6], rng, shade, pairs=rng.integers(5, 7), leaf_len=0.113)
        elif kind == 1:
            paired_shoot(c, broad[:6], rng, shade, pairs=rng.integers(6, 9), leaf_len=0.1, bend=0.3)
        else:
            paired_shoot(c, broad[:6], rng, shade, pairs=rng.integers(5, 7), leaf_len=0.1,
                         side_shoot=True)
    write_atlas("leaves_shrub_shoots", cells(shrub_cell, 28), (0.4, 0.62), paint=True)


def bake_maple(root: Path):
    """Maple shoots: a 90 cm shoot of about 35 five-lobed leaves at their
    real size (10 to 15 cm on a 20 m tree), on long stalks along a main
    stem and three side shoots, so a crown of real height is covered with
    real-size leaves in as many cards as its budget holds (2026-12-29
    review: the old sprays of 7 to 9 leaves twice real size made a maple
    read as a 6 m toy), lighter and yellower toward each shoot's tip and
    deeper at its foot (`young`), so a crown isn't one even green (the
    next review). LeafSet027's scans, autumn-coloured, are taken to
    grey and painted summer green."""
    grid = [
        (c / 3, r / 3, (c + 1) / 3, (r + 1) / 3) for r in range(3) for c in range(3)
    ]
    maple = cut_leaves(find_set(root, "LeafSet027"), "LeafSet027", grid, stem_right=False)
    # Red and yellow patches would stay in the paint as blotches: keep
    # only a little of each scan's own colour.
    flatten_scan(maple, 0.15)
    print(len(maple), "maple leaves")

    def maple_cell(c, rng, i):
        broad_spray(c, maple, rng, MAPLE, count=int(rng.integers(17, 22)), leaf_len=0.13,
                    angle=(30, 60), side_shoots=3, stalk_len=(0.25, 0.45), stem_len=0.86,
                    young=1.2)

    write_atlas("leaves_maple_sprays", cells(maple_cell, 27), (0.4, 0.62), paint=True)


def bake_birch(root: Path):
    """Birch shoots: a 50 cm hanging shoot of about 25 small, pointed,
    double-toothed leaves at their real 3 to 7 cm, on short stalks along a
    fine dark twig and two side shoots, the twig showing between them, so
    a 17 m birch's crown is a mass of fine hanging shoots rather than a
    few big leafy sprays (2026-12-29 review), lighter toward each tip
    (`young`). LeafSet014's scans, taken to grey and painted."""
    grid = [
        (c / 3, r / 2, (c + 1) / 3, (r + 1) / 2) for r in range(2) for c in range(3)
    ]
    birch = cut_leaves(find_set(root, "LeafSet014"), "LeafSet014", grid, stem_right=False)
    flatten_scan(birch, 0.4)
    print(len(birch), "birch leaves")

    def birch_cell(c, rng, i):
        broad_spray(c, birch, rng, LIGHT, count=int(rng.integers(17, 22)), leaf_len=0.1,
                    angle=(35, 70), droop=0.5, side_shoots=2, stalk_len=(0.3, 0.5), stem_len=0.92,
                    young=1.15, stem_width=(3.5, 1.2), stem_color=(0.045, 0.028, 0.022))

    write_atlas("leaves_birch_shoots", cells(birch_cell, 31), (0.4, 0.62), paint=True)


def bake_oak(root: Path):
    """Oak shoots: a 60 cm shoot of about 25 lobed English oak leaves at
    their real 7 to 12 cm, on short stalks, crowded toward the tips of a
    stout twig and three side shoots as an oak's are, so a 22 m oak's
    crown is covered with real-size leaves (2026-12-29 review), lighter
    toward each tip (`young`). LeafSet016's scans of young oak leaves,
    taken to grey and painted summer green."""
    grid = [
        (c / 3, r / 2, (c + 1) / 3, (r + 1) / 2) for r in range(2) for c in range(3)
    ]
    oak = cut_leaves(find_set(root, "LeafSet016"), "LeafSet016", grid, stem_right=False)
    flatten_scan(oak, 0.3)
    print(len(oak), "oak leaves")

    def oak_cell(c, rng, i):
        broad_spray(c, oak, rng, OAK, count=int(rng.integers(13, 17)), leaf_len=0.16,
                    angle=(30, 65), side_shoots=3, stalk_len=(0.04, 0.1), stem_len=0.84,
                    young=1.15, stem_width=(6.0, 2.0))

    write_atlas("leaves_oak_shoots", cells(oak_cell, 33), (0.4, 0.62), paint=True)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    root = Path(sys.argv[1])
    only = set(sys.argv[2:])
    if not only or "bark" in only:
        bake_bark(root)
    elif any(o.startswith("bark_") for o in only):
        # One bark alone: `bark_birch`.
        bake_bark(root, only)
    if not only or "leaves" in only:
        bake_leaves(root)
    if not only or "maple" in only:
        bake_maple(root)
    if not only or "oak" in only:
        bake_oak(root)
    if not only or "birch" in only:
        bake_birch(root)
    if not only or "shrub" in only:
        bake_shrub(root)
    if "needles" in only:
        bake_needles()


if __name__ == "__main__":
    main()
