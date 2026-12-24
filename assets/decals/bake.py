#!/usr/bin/env python3
"""Makes the built-in wear decals (see README.md): cracks, a patched pothole,
worn lane paint, tyre marks, an oil stain, gravel and leaves along a curb and
a worn dirt trail. Each is a projected decal's four maps:

  <Name>_color.png      colour (sRGB) and, in alpha, where the decal shows
  <Name>_normal.jpg     OpenGL normal map (green up the picture)
  <Name>_roughness.jpg  roughness, 0 mirror-smooth to 1 matte
  <Name>_height.jpg     height, white at the surface, black the deepest

The shapes (crack networks, the patch, the paint's wear, the tracks, the
stain, how gravel and leaves thin out away from a curb, the trail's edges)
are drawn here from seeded noise; the materials in them are Poly Haven's CC0
scans, masked by those shapes:

    python3 -I assets/decals/bake.py [--fetch] <download folder>

The download folder holds each scan's 2k JPEGs as Poly Haven names them
(<set>_diff_2k.jpg, <set>_nor_gl_2k.jpg, <set>_rough_2k.jpg, <set>_disp_2k.jpg);
with --fetch it downloads them there first. The output is the same every run.
"""

import json
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage
from scipy.spatial import cKDTree

OUT = Path(__file__).resolve().parent
AGENT = {"User-Agent": "axcenity-decal-bake/1.0"}
# Poly Haven set -> its real width in metres (from its page).
SCANS = {
    "asphalt_04": 4.04,
    "clean_asphalt": 2.1,
    "concrete_floor_worn_001": 3.0,
    "tarred_gravel": 2.2,
    "concrete_debris": 2.0,
    "dry_decay_leaves": 2.0,
    "dirt": 2.0,
    "brown_mud_02": 1.3,
}
KINDS = {"Diffuse": "diff", "nor_gl": "nor_gl", "Rough": "rough", "Displacement": "disp"}


def fetch(folder: Path) -> None:
    for set_id in SCANS:
        request = urllib.request.Request(f"https://api.polyhaven.com/files/{set_id}", headers=AGENT)
        files = json.load(urllib.request.urlopen(request))
        for kind, suffix in KINDS.items():
            target = folder / f"{set_id}_{suffix}_2k.jpg"
            if not target.exists():
                url = files[kind]["2k"]["jpg"]["url"]
                target.write_bytes(urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read())


# ---------------------------------------------------------------- helpers


class Canvas:
    """A decal's picture: `width` x `height` pixels covering `metres` across."""

    def __init__(self, width: int, height: int, metres: float, seed: int):
        self.w, self.h = width, height
        self.mpp = metres / width  # metres a pixel
        self.rng = np.random.default_rng(seed)
        ys, xs = np.mgrid[0:height, 0:width].astype(np.float32)
        self.x = xs * self.mpp  # metres from the left
        self.y = ys * self.mpp  # metres from the top

    def noise(self, scale_m: float, octaves: int = 4, stretch=(1.0, 1.0)) -> np.ndarray:
        """Fractal value noise in [0, 1], features about `scale_m` across."""
        total = np.zeros((self.h, self.w), np.float32)
        amp, norm = 1.0, 0.0
        for octave in range(octaves):
            cell = scale_m / (2**octave)
            gw = max(2, int(self.w * self.mpp / (cell * stretch[0])) + 2)
            gh = max(2, int(self.h * self.mpp / (cell * stretch[1])) + 2)
            grid = self.rng.random((gh, gw)).astype(np.float32)
            img = Image.fromarray(grid, mode="F").resize((self.w, self.h), Image.BICUBIC)
            total += amp * np.asarray(img)
            norm += amp
            amp *= 0.5
        total /= norm
        lo, hi = np.percentile(total, 1), np.percentile(total, 99)
        return np.clip((total - lo) / max(hi - lo, 1e-6), 0, 1)

    def scan(self, set_id: str, kind: str, folder: Path, shift=(0.0, 0.0)) -> np.ndarray:
        """Poly Haven scan `set_id`'s map at real size, repeated to cover."""
        source = Image.open(folder / f"{set_id}_{KINDS_BY_SHORT[kind]}_2k.jpg")
        mode = "RGB" if kind in ("diff", "nor_gl") else "L"
        source = source.convert(mode)
        side = max(8, int(round(SCANS[set_id] / self.mpp)))
        tile = np.asarray(source.resize((side, side), Image.LANCZOS)).astype(np.float32) / 255.0
        ox, oy = int(shift[0] * side), int(shift[1] * side)
        tile = np.roll(tile, (oy, ox), axis=(0, 1))
        reps = (self.h // side + 2, self.w // side + 2) + ((1,) if tile.ndim == 3 else ())
        return np.tile(tile, reps)[: self.h, : self.w]


KINDS_BY_SHORT = {"diff": "diff", "nor_gl": "nor_gl", "rough": "rough", "disp": "disp"}


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def flatten(color: np.ndarray, mpp: float, amount: float = 0.6, scale_m: float = 0.5) -> np.ndarray:
    """Takes `amount` of a colour map's broad light and dark patches out."""
    sigma = scale_m / mpp
    broad = np.stack([ndimage.gaussian_filter(color[..., c], sigma, mode="wrap") for c in range(3)], -1)
    mean = color.reshape(-1, 3).mean(0)
    return np.clip(color * (mean / np.maximum(broad, 1e-3)) ** amount, 0, 1)


def normals_from(height_m: np.ndarray, mpp: float) -> np.ndarray:
    """Tangent-space normals (x right, y up the picture) of a height field in metres."""
    dy, dx = np.gradient(height_m, mpp)
    n = np.stack([-dx, dy, np.ones_like(dx)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def scan_normals(rgb: np.ndarray, strength: float = 1.0) -> np.ndarray:
    n = rgb * 2 - 1
    n[..., :2] *= strength
    n[..., 2] = np.maximum(n[..., 2], 0.05)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def combine(base: np.ndarray, detail: np.ndarray, share=1.0) -> np.ndarray:
    """`detail`'s bumps laid over `base`'s slopes (`share` of them, per pixel)."""
    share = np.asarray(share, np.float32)
    if share.ndim == 2:
        share = share[..., None]
    n = np.concatenate([base[..., :2] + detail[..., :2] * share, base[..., 2:] * (1 + (detail[..., 2:] - 1) * share)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


class Lines:
    """Crack centrelines, drawn as pixels, each with a half-width in metres."""

    def __init__(self, canvas: Canvas):
        self.c = canvas
        self.mask = Image.new("L", (canvas.w, canvas.h), 0)
        self.width = Image.new("F", (canvas.w, canvas.h), 0.0)
        self.draw = ImageDraw.Draw(self.mask)
        self.draw_w = ImageDraw.Draw(self.width)

    def walk(self, start, heading, length_m, half_m, wander=0.6, branch=0.0, depth=0):
        """A crack from `start` (metres) heading `heading` (radians): it bends
        gently (`wander` radians a square-root metre), kinks now and then
        (once a metre or so), is jagged at the millimetre scale and branches
        `branch` times a metre; it thins toward its end."""
        rng = self.c.rng
        step = 3 * self.c.mpp
        x, y = start
        steps = int(length_m / step)
        # It turns about its first heading, never round in a loop: a
        # crack runs across the stress that opened it.
        base, turn = heading, 0.0
        for i in range(steps):
            turn = turn * (1 - 0.6 * step) + rng.normal(0, wander * np.sqrt(step))
            if rng.random() < 0.8 * step:
                turn += rng.normal(0, 0.35)  # a kink
            turn = float(np.clip(turn, -0.9, 0.9))
            heading = base + turn
            nx, ny = x + np.cos(heading) * step, y + np.sin(heading) * step
            # Jagged: each point a millimetre or so off the line.
            jx, jy = rng.normal(0, 0.0008, 2)
            taper = min(1.0, 2.0 * (1 - i / steps) + 0.1)
            half = half_m * taper * (0.7 + 0.6 * rng.random())
            p0 = ((x) / self.c.mpp, (y) / self.c.mpp)
            p1 = ((nx + jx) / self.c.mpp, (ny + jy) / self.c.mpp)
            self.draw.line([p0, p1], fill=255, width=1)
            self.draw_w.line([p0, p1], fill=float(half), width=1)
            if depth < 2 and rng.random() < branch * step:
                side = 1 if rng.random() < 0.5 else -1
                self.walk((nx, ny), heading + side * rng.uniform(0.5, 1.2),
                          length_m * rng.uniform(0.1, 0.3) * (1 - i / steps) + 0.05,
                          half * 0.65, wander * 1.2, branch * 0.5, depth + 1)
            x, y = nx + jx, ny + jy

    def field(self):
        """Distance (metres) to the nearest crack and that crack's half-width."""
        mask = np.asarray(self.mask) > 0
        if not mask.any():
            inf = np.full(mask.shape, 1e3, np.float32)
            return inf, np.zeros_like(inf)
        distance, (iy, ix) = ndimage.distance_transform_edt(~mask, return_indices=True)
        half = np.asarray(self.width)[iy, ix]
        return distance.astype(np.float32) * self.c.mpp, half.astype(np.float32)


def voronoi_cracks(c: Canvas, cell_m: float, warp_m: float, region: np.ndarray):
    """An alligator net: the edges of warped Voronoi cells, as distance (metres)
    to the nearest edge, where `region` is above 0."""
    area = c.w * c.h * c.mpp**2
    count = int(area / cell_m**2)
    sites = np.stack([c.rng.random(count) * c.w * c.mpp, c.rng.random(count) * c.h * c.mpp], -1)
    wx = (c.noise(cell_m * 0.8, 3) - 0.5) * 2 * warp_m
    wy = (c.noise(cell_m * 0.8, 3) - 0.5) * 2 * warp_m
    points = np.stack([(c.x + wx).ravel(), (c.y + wy).ravel()], -1)
    d, _ = cKDTree(sites).query(points, k=2, workers=-1)
    edge = ((d[:, 1] - d[:, 0]) * 0.5).reshape(c.h, c.w).astype(np.float32)
    return np.where(region > 0, edge, 1e3)


def blob(c: Canvas, cx, cy, rx, ry, rough_m, amount=0.35, seed_scale=1.0):
    """A soft-edged irregular blob around (cx, cy) metres: 1 inside, 0 out."""
    n = c.noise(rough_m * seed_scale, 4)
    r = np.sqrt(((c.x - cx) / rx) ** 2 + ((c.y - cy) / ry) ** 2)
    return 1.0 - r - (n - 0.5) * 2 * amount


class Decal:
    def __init__(self, c: Canvas):
        self.c = c
        self.color = np.zeros((c.h, c.w, 3), np.float32)
        self.alpha = np.zeros((c.h, c.w), np.float32)
        self.height = np.ones((c.h, c.w), np.float32)  # 1 = the surface
        self.rough = np.full((c.h, c.w), 0.85, np.float32)
        self.normal = np.zeros((c.h, c.w, 3), np.float32)
        self.normal[..., 2] = 1

    def layer(self, alpha, color, height=None, rough=None, normal=None):
        """Lays a layer over what's there, by `alpha` (0 to 1 per pixel)."""
        a = np.clip(alpha, 0, 1).astype(np.float32)
        a3 = a[..., None]
        self.color = self.color * (1 - a3) + np.broadcast_to(color, self.color.shape) * a3
        if height is not None:
            self.height = self.height * (1 - a) + height * a
        if rough is not None:
            self.rough = self.rough * (1 - a) + rough * a
        if normal is not None:
            n = self.normal * (1 - a3) + normal * a3
            self.normal = n / np.linalg.norm(n, axis=-1, keepdims=True)
        self.alpha = 1 - (1 - self.alpha) * (1 - a)

    def save(self, name: str, depth_m: float, detail=None, detail_share=1.0) -> None:
        """Writes the four maps. The normals are the height field's slopes
        (`depth_m` from white to black) with `detail` (a scan's normals)
        over them."""
        c = self.c
        shape = normals_from(self.height * depth_m, c.mpp)
        n = combine(shape, self.normal, 1.0)
        if detail is not None:
            n = combine(n, detail, detail_share)
        a = np.clip(self.alpha, 0, 1)
        # Where it doesn't show, the colour of what does (so mipmaps don't
        # darken its edges), flat normals, its average roughness and the
        # surface's height.
        shown = a > 0.02
        weights = a[..., None]
        mean = (self.color * weights).reshape(-1, 3).sum(0) / max(weights.sum(), 1e-6)
        grow = ndimage.grey_dilation(a, size=5)
        fill = grow < 0.02
        color = np.where(fill[..., None], mean, self.color)
        n = np.where(fill[..., None], np.array([0, 0, 1], np.float32), n)
        rough = np.where(fill, (self.rough * a).sum() / max(a.sum(), 1e-6), self.rough)
        height = np.where(fill, 1.0, self.height)
        rgba = np.concatenate([color, a[..., None]], -1)
        Image.fromarray((np.clip(rgba, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA").save(OUT / f"{name}_color.png")
        normal = (n * 0.5 + 0.5) * 255 + 0.5
        Image.fromarray(np.clip(normal, 0, 255).astype(np.uint8), "RGB").save(OUT / f"{name}_normal.jpg", quality=92)
        Image.fromarray((np.clip(rough, 0, 1) * 255 + 0.5).astype(np.uint8), "L").save(OUT / f"{name}_roughness.jpg", quality=92)
        Image.fromarray((np.clip(height, 0, 1) * 255 + 0.5).astype(np.uint8), "L").save(OUT / f"{name}_height.jpg", quality=95)
        print(f"{name}: {c.w}x{c.h}, {shown.mean() * 100:.0f}% shown")


def crack_profile(distance, half, bevel_m):
    """Height across a crack: its floor at 0, rising to the surface (1) over
    its half-width, then a rounded lip `bevel_m` wide."""
    inside = np.clip(distance / np.maximum(half, 1e-5), 0, 1)
    floor = 0.05 + 0.95 * inside**1.6
    lip = 1 - 0.2 * (1 - smooth(0, bevel_m, distance - half))
    return np.where(distance < half, floor * 0.8, lip)


# ---------------------------------------------------------------- the decals


def asphalt_cracks(folder: Path) -> None:
    """Alligator cracking in a patch of worn asphalt, with two long cracks
    through it, ravelled edges and grime gathered along them."""
    c = Canvas(1024, 1024, 3.0, seed=11)
    region = blob(c, 1.5, 1.5, 1.15, 1.05, 0.6, 0.4)
    net = voronoi_cracks(c, 0.22, 0.03, region - 0.08 * c.noise(0.3))
    lines = Lines(c)
    lines.walk((0.0, 0.85), 0.12, 3.2, 0.0045, 0.5, 1.0)
    lines.walk((1.9, 0.0), 1.66, 3.1, 0.004, 0.5, 0.8)
    long_d, long_half = lines.field()
    thin = c.noise(0.15, 3)
    net_half = (0.0008 + 0.0022 * thin**1.5) * smooth(0.0, 0.25, region)
    distance = np.minimum(net, long_d)
    half = np.where(net < long_d, net_half, long_half)
    near = distance - half
    d = Decal(c)
    scan = flatten(c.scan("asphalt_04", "diff", folder), c.mpp)
    scan_rough = c.scan("asphalt_04", "rough", folder)
    detail = scan_normals(c.scan("asphalt_04", "nor_gl", folder))
    grain = c.scan("asphalt_04", "disp", folder)
    # Grime gathered beside the cracks.
    # The cracked patch is older and grimier all over, fading out at its
    # edge, so it has no outline.
    aged = smooth(-0.15, 0.35, region) * (0.12 + 0.12 * c.noise(0.2, 3))
    d.layer(aged, np.array([0.05, 0.047, 0.044]), rough=np.full_like(aged, 0.9))
    halo = (1 - smooth(0.0, 0.05, near)) * (0.2 + 0.25 * c.noise(0.08))
    halo *= np.where(net < long_d, smooth(0.0, 0.3, region), 1.0)
    d.layer(halo * (half > 0) * (near < 0.06), np.array([0.05, 0.047, 0.044]), rough=np.full_like(halo, 0.9))
    # Ravelled edges: the asphalt's grains loosened and gone along a crack.
    ravel = (near < 0.004 + 0.012 * c.noise(0.05) ** 2) & (c.noise(0.02, 3) > 0.5) & (half > 0)
    ravel_a = ndimage.gaussian_filter(ravel.astype(np.float32), 0.8) * (0.4 + 0.6 * grain)
    d.layer(ravel_a, scan * 0.32, height=0.72 + 0.2 * grain, rough=scan_rough)
    # The cracks: dark, damp grit down in them.
    crack = (distance < half + 1.5 * c.mpp).astype(np.float32)
    inside_color = np.array([0.035, 0.031, 0.028]) * (0.7 + 0.6 * c.noise(0.02))[..., None]
    lip = (near < 0.004) & (half > 0)
    d.layer(ndimage.gaussian_filter(np.maximum(crack, lip * 0.5), 0.6), np.where(crack[..., None] > 0, inside_color, scan * 0.25),
            height=crack_profile(distance, half, 0.004), rough=np.where(crack > 0, 0.95, scan_rough))
    d.save("AsphaltCracks", 0.02, detail, d.alpha * 0.6)


def concrete_cracks(folder: Path) -> None:
    """Long cracks across a concrete slab, branching, with chipped spalls."""
    c = Canvas(1024, 1024, 3.0, seed=23)
    lines = Lines(c)
    lines.walk((0.0, 1.1), 0.1, 3.2, 0.0018, 0.45, 0.6)
    lines.walk((1.3, 0.0), 1.45, 3.1, 0.0015, 0.45, 0.5)
    lines.walk((3.0, 2.3), 3.5, 1.6, 0.0012, 0.5, 0.6)
    lines.walk((0.4, 3.0), -1.2, 1.2, 0.0009, 0.5, 0.0)
    distance, half = lines.field()
    near = distance - half
    d = Decal(c)
    scan = flatten(c.scan("concrete_floor_worn_001", "diff", folder), c.mpp)
    scan_rough = c.scan("concrete_floor_worn_001", "rough", folder)
    detail = scan_normals(c.scan("concrete_floor_worn_001", "nor_gl", folder))
    halo = (1 - smooth(0.0, 0.03, near)) * (0.18 + 0.25 * c.noise(0.06))
    d.layer(halo * (near < 0.04), np.array([0.16, 0.155, 0.15]), rough=np.full_like(halo, 0.88))
    # Spalls: small chips broken out of the edges.
    chips = (near < 0.006 + 0.025 * c.noise(0.03, 3) ** 3) & (c.noise(0.05, 2) > 0.6)
    chips_a = ndimage.gaussian_filter(chips.astype(np.float32), 0.8)
    rubble = c.scan("concrete_debris", "disp", folder)
    d.layer(chips_a, scan * 0.55, height=0.55 + 0.3 * rubble, rough=np.full_like(chips_a, 0.92))
    crack = (distance < half + 1.2 * c.mpp).astype(np.float32)
    inside_color = np.array([0.07, 0.068, 0.064]) * (0.7 + 0.6 * c.noise(0.02))[..., None]
    lip = near < 0.0025
    d.layer(ndimage.gaussian_filter(np.maximum(crack, lip * 0.45), 0.5), np.where(crack[..., None] > 0, inside_color, scan * 0.45),
            height=crack_profile(distance, half, 0.003), rough=np.where(crack > 0, 0.95, scan_rough))
    d.save("ConcreteCracks", 0.015, detail, d.alpha * 0.6)


def patched_pothole(folder: Path) -> None:
    """A pothole filled with fresh asphalt and sealed round with tar, a
    smaller pothole beside it and cracks running out from the patch."""
    c = Canvas(1024, 768, 1.6, seed=37)
    # A rounded, ragged rectangle.
    px = np.abs(c.x - 0.8) / 0.55
    py = np.abs(c.y - 0.6) / 0.38
    box = 1 - (px**6 + py**6) ** (1 / 6)
    ragged = box - (c.noise(0.12, 4) - 0.5) * 0.12
    patch = smooth(0.0, 0.004, ragged)
    wide = c.noise(0.15, 3)
    band = smooth(-0.04 - 0.07 * wide, -0.02 - 0.04 * wide, ragged) * (1 - patch)
    d = Decal(c)
    old = flatten(c.scan("asphalt_04", "diff", folder), c.mpp)
    lines = Lines(c)
    lines.walk((1.32, 0.25), -0.5, 0.45, 0.0025, 0.6, 2.0)
    lines.walk((0.26, 0.95), 2.4, 0.4, 0.002, 0.6, 2.0)
    lines.walk((1.3, 0.95), 0.6, 0.35, 0.0018, 0.6, 1.0)
    distance, half = lines.field()
    crack = distance < half + c.mpp
    d.layer(ndimage.gaussian_filter((crack | (distance < half + 0.003)).astype(np.float32) * 0.9, 0.6), np.array([0.035, 0.032, 0.03]),
            height=crack_profile(distance, half, 0.003), rough=np.full((c.h, c.w), 0.95))
    # A small open pothole: broken edge, gravel in it.
    hole = blob(c, 1.42, 0.62, 0.075, 0.06, 0.04, 0.3)
    hole_a = smooth(0.0, 0.08, hole)
    gravel = c.scan("tarred_gravel", "diff", folder)
    gravel_h = c.scan("tarred_gravel", "disp", folder)
    d.layer(smooth(-0.35, 0.0, hole) * 0.5, old * 0.5, rough=np.full_like(hole, 0.9))
    d.layer(hole_a, gravel * 0.55, height=0.1 + 0.3 * gravel_h, rough=np.full_like(hole, 0.95))
    # The fill: darker, newer asphalt, a little sunk.
    fill = flatten(c.scan("tarred_gravel", "diff", folder, (0.3, 0.6)), c.mpp) * 0.9
    fill_h = c.scan("tarred_gravel", "disp", folder, (0.3, 0.6))
    fill_r = c.scan("tarred_gravel", "rough", folder, (0.3, 0.6))
    d.layer(patch, fill, height=0.72 + 0.18 * fill_h - 0.08 * c.noise(0.4, 2), rough=fill_r)
    # The tar seal round it: black, smoother, wider where it was poured.
    tar = np.array([0.022, 0.021, 0.02]) * (0.85 + 0.3 * c.noise(0.03))[..., None]
    d.layer(band, tar, height=np.full_like(band, 0.97), rough=0.3 + 0.25 * c.noise(0.06), normal=np.dstack([np.zeros_like(band), np.zeros_like(band), np.ones_like(band)]))
    detail = scan_normals(c.scan("tarred_gravel", "nor_gl", folder, (0.3, 0.6)))
    d.save("PatchedPothole", 0.03, detail, patch * 0.8 + hole_a * 0.8)


def worn_lane_paint(folder: Path) -> None:
    """A white lane line 12 cm wide (tint it with the decal's Color: yellow
    for a centre line), worn off the asphalt's high grains and in tyre
    streaks, with ragged edges and chipped ends."""
    c = Canvas(2048, 256, 3.0, seed=41)
    grain = c.scan("clean_asphalt", "disp", folder)
    lo, hi = np.percentile(grain, 2), np.percentile(grain, 98)
    grain = np.clip((grain - lo) / (hi - lo), 0, 1)
    edge = (c.noise(0.02, 3) - 0.5) * 0.008
    across = np.abs(c.y - c.h * c.mpp / 2) + edge
    along = np.minimum(c.x, c.w * c.mpp - c.x) + (c.noise(0.03, 3) - 0.5) * 0.02
    stripe = smooth(0.06, 0.057, across) * smooth(0.04, 0.05, along)
    wear = c.noise(0.5, 4, (6.0, 1.0)) * 0.6 + c.noise(0.08, 3) * 0.4
    kept = smooth(0.66, 0.52, grain * 0.55 + wear * 0.45)
    paint = stripe * kept
    dirt = 0.78 + 0.18 * c.noise(0.2, 3)
    color = np.stack([dirt, dirt * 0.99, dirt * 0.97], -1)
    d = Decal(c)
    detail = scan_normals(c.scan("clean_asphalt", "nor_gl", folder), 0.5)
    d.layer(paint, color, height=np.ones_like(paint), rough=0.5 + 0.2 * (1 - kept))
    d.save("WornLanePaint", 0.002, detail, 1.0)


def tire_marks(folder: Path) -> None:
    """Skid marks of a car's two tyres, 1.55 m apart, along the picture:
    dark rubber laid in streaks with the tread's grooves, faint at the ends."""
    c = Canvas(2048, 1024, 4.0, seed=53)
    length = c.w * c.mpp
    curve = 0.06 * np.sin(c.x / length * np.pi * 1.2 + 0.3)
    d = Decal(c)
    for middle in (1.0 - 0.775, 1.0 + 0.775):
        across = c.y - middle - curve - (c.noise(0.6, 2) - 0.5) * 0.02
        width = 0.2
        inside = smooth(width / 2 + 0.01, width / 2 - 0.01, np.abs(across))
        grooves = 1 - 0.55 * smooth(0.006, 0.0, np.abs(((across / width + 0.5) * 5) % 1 - 0.5) * width / 5)
        streaks = 0.55 + 0.45 * c.noise(0.4, 4, (10.0, 0.4))
        ends = smooth(0.0, 0.9, c.x) * smooth(length, length - 0.6, c.x)
        strength = inside * grooves * streaks * ends * 0.8
        d.layer(strength, np.array([0.018, 0.017, 0.017]), rough=np.full_like(strength, 0.5))
    d.save("TireMarks", 0.001)


def oil_stain(folder: Path) -> None:
    """A dark oil stain: fresh and glossy in the middle, dried and dull at its
    rim, with drops round it."""
    c = Canvas(1024, 1024, 1.2, seed=67)
    shape = blob(c, 0.6, 0.62, 0.36, 0.3, 0.25, 0.45)
    for _ in range(7):
        r = c.rng.uniform(0.012, 0.04)
        angle = c.rng.uniform(0, 2 * np.pi)
        reach = c.rng.uniform(0.38, 0.52)
        drop = 1 - np.sqrt((c.x - 0.6 - np.cos(angle) * reach) ** 2 + (c.y - 0.62 - np.sin(angle) * reach * 0.85) ** 2) / r
        shape = np.maximum(shape, drop - (c.noise(0.02) - 0.5) * 0.5)
    shape = shape - (c.noise(0.04, 3) - 0.5) * 0.12
    inside = smooth(0.0, 0.012, shape)
    rim = smooth(0.0, 0.01, shape) * smooth(0.06, 0.02, shape)
    # Rings left where it spread and stopped.
    rings = smooth(0.006, 0.0, np.abs(((shape + 0.02 * c.noise(0.05)) * 14) % 1 - 0.5) / 14) * smooth(0.0, 0.05, shape) * 0.4
    fresh = smooth(0.12, 0.5, shape)
    shade = (0.55 + 0.45 * c.noise(0.05, 4)) * (1 - rings)
    color = np.array([0.03, 0.028, 0.026]) * shade[..., None] * (1 + 0.6 * rim[..., None])
    # A faint film of colour in the fresh middle.
    film = (c.noise(0.06, 2) - 0.5) * 0.25 * fresh
    color = color * np.stack([1 + film, 1 - 0.3 * film, 1 - film], -1)
    d = Decal(c)
    flat = np.dstack([np.zeros_like(shape), np.zeros_like(shape), np.ones_like(shape)])
    d.layer(inside * (0.65 + 0.3 * fresh), color, rough=0.55 - 0.45 * fresh, normal=flat)
    d.save("OilStain", 0.001)


def along_curb(c: Canvas, reach_m: float):
    """How thickly what gathers along a curb lies: the picture's top edge is
    against the curb; it thins out over `reach_m`, heaped here and there."""
    heaps = c.noise(0.5, 3, (3.0, 1.0))
    reach = reach_m * (0.5 + 0.9 * heaps)
    return np.exp(-c.y / np.maximum(reach, 0.02) * 1.4), heaps


def curb_gravel(folder: Path) -> None:
    """Grit, gravel and broken bits swept against a curb (the picture's top
    edge), thinning to single stones away from it."""
    c = Canvas(2048, 512, 3.0, seed=79)
    thick, heaps = along_curb(c, 0.32)
    stones = c.scan("concrete_debris", "disp", folder)
    color = flatten(c.scan("concrete_debris", "diff", folder), c.mpp, 0.4)
    rough = c.scan("concrete_debris", "rough", folder)
    detail = scan_normals(c.scan("concrete_debris", "nor_gl", folder))
    d = Decal(c)
    # Fine grit and dust under the stones.
    dust = smooth(0.15, 0.6, thick + (c.noise(0.05, 3) - 0.5) * 0.4)
    d.layer(dust * 0.45, ndimage.gaussian_filter(color, (3, 3, 0)), height=0.75 + 0.15 * stones, rough=np.full_like(dust, 0.92))
    # Stones: the scan's tallest first, more of them where it lies thick.
    present = smooth(0.0, 0.05, stones - (0.8 - 0.65 * thick))
    d.layer(present, color, height=0.55 + 0.45 * stones, rough=rough)
    d.save("CurbGravel", 0.012, detail, present)


def curb_leaves(folder: Path) -> None:
    """Dirt washed against a curb (the picture's top edge) with fallen leaves
    in it and scattered beyond it."""
    c = Canvas(2048, 512, 3.0, seed=83)
    thick, heaps = along_curb(c, 0.3)
    dirt = flatten(c.scan("dirt", "diff", folder), c.mpp, 0.5)
    # Grey-brown street dirt, not the scan's orange earth.
    grey = dirt.mean(-1, keepdims=True)
    dirt = (dirt * 0.45 + grey * 0.55) * np.array([1.0, 0.95, 0.86])
    dirt_h = c.scan("dirt", "disp", folder)
    leaves = c.scan("dry_decay_leaves", "diff", folder)
    leaves_h = c.scan("dry_decay_leaves", "disp", folder)
    leaves_r = c.scan("dry_decay_leaves", "rough", folder)
    detail = scan_normals(c.scan("dry_decay_leaves", "nor_gl", folder))
    d = Decal(c)
    band = smooth(0.25, 0.55, thick + (c.noise(0.06, 4) - 0.5) * 0.45)
    d.layer(band * 0.95, dirt * 0.85, height=0.7 + 0.25 * dirt_h, rough=np.full_like(band, 0.93))
    # Dark damp edge where the water ran.
    wet = smooth(0.25, 0.32, thick) * smooth(0.45, 0.3, thick) * 0.15
    d.layer(wet, np.array([0.06, 0.045, 0.03]), rough=np.full_like(wet, 0.6))
    spread = c.noise(0.3, 3)
    present = smooth(0.0, 0.05, leaves_h - (0.74 - 0.5 * thick - 0.2 * spread))
    d.layer(present, leaves, height=0.6 + 0.4 * leaves_h, rough=leaves_r)
    d.save("CurbLeaves", 0.01, detail, present)


def dirt_trail(folder: Path) -> None:
    """A worn dirt trail along the picture, trodden lower in the middle, its
    edges breaking up into the ground beside it."""
    c = Canvas(2048, 1024, 4.0, seed=97)
    middle = 1.0 + (c.noise(1.5, 2, (1.0, 8.0)) - 0.5) * 0.35
    half = 0.42 + (c.noise(1.0, 3, (1.0, 8.0)) - 0.5) * 0.25
    across = np.abs(c.y - middle) / half
    ragged = across + (c.noise(0.25, 3) - 0.5) * 0.25 + (c.noise(0.03, 3) - 0.5) * 0.35
    trail = smooth(1.05, 0.8, ragged)
    mud = flatten(c.scan("brown_mud_02", "diff", folder), c.mpp, 0.5)
    mud_h = c.scan("brown_mud_02", "disp", folder)
    mud_r = c.scan("brown_mud_02", "rough", folder)
    dust = flatten(c.scan("dirt", "diff", folder), c.mpp, 0.5)
    dust_h = c.scan("dirt", "disp", folder)
    mix = smooth(0.3, 0.8, c.noise(0.4, 3) * 0.6 + across * 0.5)[..., None]
    color = mud * (1 - mix) + dust * mix
    height = (1 - 0.55 * smooth(1.0, 0.2, across)) * 0.75 + 0.25 * (mud_h * (1 - mix[..., 0]) + dust_h * mix[..., 0])
    detail = scan_normals(c.scan("brown_mud_02", "nor_gl", folder))
    d = Decal(c)
    # Dust thrown up on the ground beside it.
    beside = smooth(1.5, 0.95, ragged) * smooth(0.5, 0.7, c.noise(0.02, 3)) * 0.45
    d.layer(beside, dust * 1.1, height=np.full_like(trail, 0.95), rough=np.full_like(trail, 0.9))
    d.layer(trail, color, height=height, rough=mud_r)
    d.save("DirtTrail", 0.05, detail, trail)


def main() -> None:
    args = [a for a in sys.argv[1:] if a != "--fetch"]
    if len(args) != 1:
        sys.exit(__doc__)
    folder = Path(args[0])
    if "--fetch" in sys.argv:
        folder.mkdir(parents=True, exist_ok=True)
        fetch(folder)
    for make in (asphalt_cracks, concrete_cracks, patched_pothole, worn_lane_paint, tire_marks, oil_stain, curb_gravel, curb_leaves, dirt_trail):
        make(folder)


if __name__ == "__main__":
    main()
