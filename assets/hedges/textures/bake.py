# Draws the clipped hedges' leaf atlases (our own work: no photographs or
# scans). One atlas for each look, 1024 pixels square, in 2 x 2 cells:
#
#   cell 0      the youngest sprig, lightest (the top's new growth)
#   cells 1-3   older sprigs, each a little darker
#
# each a cut shoot's tip with its leaves and two side shoots, the twig's
# foot at the bottom middle of its cell, cut out in alpha. And a tile of
# the hedge's inside, leaves over leaves in the shade between the twigs,
# opaque, which repeats across and up.
#
# The generator (crates/procedural/src/hedge) picks cells by that layout:
# change both together.
#
# Writes, for each look (privet, boxwood, yew):
#   hedge_<look>.png         colour, cut-out in alpha
#   hedge_<look>_normal.jpg  OpenGL normal map
#   hedge_<look>_orm.jpg     occlusion, roughness, metalness
#   hedge_<look>_inside.jpg, _inside_normal.jpg, _inside_orm.jpg  the
#                            inside's tile, 512 pixels square (privet's 1024)
#   hedge_<look>_far.png, _far_normal.jpg, _far_orm.jpg  the simpler
#                            copies' atlas: sprigs and inside in one
#                            (`far_atlas`)
#
#   pip install pillow numpy
#   python3 -I bake.py [out folder]
import math
import sys

import numpy as np
from PIL import Image

out = sys.argv[1] if len(sys.argv) > 1 else '.'
SIZE = 1024
CELL = SIZE // 2
# Drawn at twice the size, then halved, so edges are smooth.
SS = 2


class Canvas:
    """A cell being drawn: colour, coverage, height and roughness, with a
    depth per pixel so later leaves lie over earlier ones."""

    def __init__(self, size, background=None):
        self.n = size * SS
        self.color = np.zeros((self.n, self.n, 3), np.float32)
        self.alpha = np.zeros((self.n, self.n), np.float32)
        self.height = np.zeros((self.n, self.n), np.float32)
        self.rough = np.ones((self.n, self.n), np.float32)
        self.occl = np.ones((self.n, self.n), np.float32)
        if background is not None:
            self.color[:] = background
            self.alpha[:] = 1.0
            self.occl[:] = 0.55

    def leaf(self, base, angle, length, width, color, shape, rough, lift, rng):
        """One leaf from `base` (pixels, in the cell at size 1) pointing
        `angle` (radians, 0 up), `length` and widest `width` long;
        `shape` how full it is (`w(t) = sin(pi t)^shape`, skewed toward
        the stalk), `lift` how high it lies over what's under it."""
        s = SS
        bx, by = base[0] * s, base[1] * s
        L, W = length * s, width * s
        ux, uy = math.sin(angle), -math.cos(angle)
        vx, vy = -uy, ux
        corners = [(bx + ux * a + vx * b, by + uy * a + vy * b)
                   for a in (0, L) for b in (-W, W)]
        x0 = max(int(min(c[0] for c in corners)) - 2, 0)
        x1 = min(int(max(c[0] for c in corners)) + 3, self.n)
        y0 = max(int(min(c[1] for c in corners)) - 2, 0)
        y1 = min(int(max(c[1] for c in corners)) + 3, self.n)
        if x1 <= x0 or y1 <= y0:
            return
        ys, xs = np.mgrid[y0:y1, x0:x1].astype(np.float32)
        dx, dy = xs - bx, ys - by
        a = (dx * ux + dy * uy) / L
        b = (dx * vx + dy * vy) / W
        t = np.clip(a, 0.0, 1.0)
        # Widest a little below the middle; a short stalk at the foot.
        half = np.clip(np.sin(np.pi * t ** 0.85), 0.0, 1.0) ** shape
        inside = (a > 0.04) & (a < 1.0) & (np.abs(b) < half)
        if not inside.any():
            return
        across = np.where(inside, b / np.maximum(half, 1e-3), 0.0)
        dome = np.sqrt(np.clip(1.0 - across ** 2, 0.0, 1.0)) * np.clip(np.sin(np.pi * t), 0.0, 1.0) ** 0.5
        # The midrib's groove, and the blade folded a little along it.
        rib = np.exp(-(across / 0.08) ** 2) * 0.25
        h = lift + 0.6 * dome - rib
        top = inside & (h > self.height[y0:y1, x0:x1] - 0.02) | inside & (self.alpha[y0:y1, x0:x1] < 0.5)
        if not top.any():
            return
        # Lighter at the tip and toward the edges' shine; the rib paler.
        tone = (0.88 + 0.16 * t + 0.08 * across) * (1.0 + 0.25 * rib)
        tone *= 1.0 + 0.06 * (rng.random() - 0.5)
        c = np.asarray(color, np.float32)[None, None, :] * tone[..., None]
        region = (slice(y0, y1), slice(x0, x1))
        self.color[region][top] = c[top]
        self.alpha[region][top] = 1.0
        self.height[region][top] = h[top]
        self.rough[region][top] = rough
        self.occl[region][top] = 0.75 + 0.25 * np.clip(lift, 0.0, 1.0)

    def twig(self, points, width, color):
        """A woody twig along `points` (cell pixels at size 1)."""
        s = SS
        for (ax, ay), (bx, by) in zip(points, points[1:]):
            steps = max(int(math.hypot(bx - ax, by - ay) * s), 1)
            for k in range(steps + 1):
                f = k / steps
                x, y = (ax + (bx - ax) * f) * s, (ay + (by - ay) * f) * s
                r = width * s / 2
                x0, x1 = int(x - r - 1), int(x + r + 2)
                y0, y1 = int(y - r - 1), int(y + r + 2)
                x0, y0 = max(x0, 0), max(y0, 0)
                x1, y1 = min(x1, self.n), min(y1, self.n)
                if x1 <= x0 or y1 <= y0:
                    continue
                yy, xx = np.mgrid[y0:y1, x0:x1].astype(np.float32)
                d = np.hypot(xx - x, yy - y)
                on = d < r
                region = (slice(y0, y1), slice(x0, x1))
                self.color[region][on] = color
                self.alpha[region][on] = 1.0
                self.height[region][on] = np.maximum(self.height[region][on], 0.3)
                self.rough[region][on] = 0.85
                self.occl[region][on] = 0.7

    def images(self):
        """Colour (RGBA), normal and ORM at size 1."""
        alpha = self.alpha
        # Normals from the height field, steeper where leaves lie over others.
        h = self.height * 14.0
        gx = np.zeros_like(h)
        gy = np.zeros_like(h)
        gx[:, 1:-1] = (h[:, 2:] - h[:, :-2]) / 2
        gy[1:-1, :] = (h[2:, :] - h[:-2, :]) / 2
        n = np.stack([-gx, gy, np.ones_like(h)], axis=-1)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        # Height steps between leaves are edges, not slopes: keep them soft.
        n[..., :2] = np.clip(n[..., :2], -0.6, 0.6)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        n[alpha < 0.5] = (0.0, 0.0, 1.0)
        def half(a):
            shape = (a.shape[0] // SS, SS, a.shape[1] // SS, SS) + a.shape[2:]
            return a.reshape(shape).mean(axis=(1, 3))
        color = half(self.color * alpha[..., None])
        cover = half(alpha)
        color = np.where(cover[..., None] > 1e-3, color / np.maximum(cover[..., None], 1e-3), 0.0)
        # Bleed the edge colour into the cut-out so mips don't fringe.
        dark = cover < 0.02
        color[dark] = color[~dark].mean(axis=0) if (~dark).any() else 0.0
        rgba = np.concatenate([color, cover[..., None]], axis=-1)
        normal = half(n)
        normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
        orm = np.stack([half(self.occl), half(self.rough), np.zeros(cover.shape, np.float32)], axis=-1)
        return rgba, normal, orm


def srgb(c):
    return [v / 255.0 for v in c]


# Each look: leaf colours (young, old), twig colour, leaf size and shape,
# how leaves sit on a twig, roughness, inside tile's darkness.
LOOKS = {
    # Privet (Ligustrum ovalifolium): opposite oval leaves 3-5 cm long,
    # glossy mid green, on a sprig about 15 cm long.
    # Its inside tile is twice as wide (30 cm), with dark pockets 3-10 cm
    # across between the leaf clumps, dark leaves deep in them.
    'privet': dict(young=(64, 100, 44), old=(28, 56, 26), twig=(78, 66, 48),
                   leaf=(118, 50), shape=0.85, pairs=6, spread=(0.7, 1.0),
                   rough=0.45, inside=(14, 22, 9), inside_size=1024, pockets=40),
    # Box (Buxus sempervirens): small rounded opposite leaves 1.5-2.5 cm,
    # yellow-green at the tips, darker deeper in.
    'boxwood': dict(young=(112, 138, 46), old=(70, 100, 34), twig=(110, 104, 64),
                    leaf=(64, 36), shape=0.7, pairs=9, spread=(0.6, 0.9),
                    rough=0.55, inside=(22, 36, 12), sprig_tone=0.84,
                    # The face is the tile itself (14 cm): leaves light and
                    # dark side by side, not one even layer.
                    contrast=True, even=True, pockets=70),
    # Yew (Taxus baccata): flat needles 2-3 cm in two rows along the
    # shoot, very dark green above, the new tips brighter.
    'yew': dict(young=(66, 100, 40), old=(34, 60, 26), twig=(96, 80, 42),
                leaf=(84, 9), shape=0.35, pairs=24, spread=(1.25, 1.45),
                rough=0.6, inside=(14, 26, 10)),
}


def sprig(canvas, look, rng, ox, oy, scale, lean=0.0, age=1.0):
    """A twig's tip from its foot at (ox, oy), bending a little, leaves in
    pairs along it, alternately facing and turned edge on (seen from
    above, decussate pairs)."""
    age *= look.get('sprig_tone', 1.0)
    young, old = np.array(srgb(look['young'])) * age, np.array(srgb(look['old'])) * age
    length = CELL * 0.82 * scale
    bend = (rng.random() - 0.5) * 0.5
    points = []
    for k in range(13):
        f = k / 12
        a = lean + bend * f * f
        points.append((ox + math.sin(a) * length * f * 0.9, oy - math.cos(a) * length * f))
    leaf_len, leaf_w = look['leaf']
    pairs = look['pairs']
    canvas.twig(points, 4.0 * scale + 1.0, srgb(look['twig']))
    for p in range(pairs):
        f = 0.14 + 0.86 * (p + 0.5) / pairs
        i = min(int(f * 12), 11)
        frac = f * 12 - i
        x = points[i][0] + (points[i + 1][0] - points[i][0]) * frac
        y = points[i][1] + (points[i + 1][1] - points[i][1]) * frac
        along = math.atan2(points[i + 1][0] - points[i][0], -(points[i + 1][1] - points[i][1]))
        # Leaves smaller toward the tip; every other pair turned edge on.
        size = (1.0 - 0.45 * f) * scale * (0.9 + 0.2 * rng.random())
        edge_on = look['pairs'] < 12 and p % 2 == 1
        across = 0.55 if edge_on else 1.0
        if not (0 < x < CELL and 0 < y < CELL):
            continue
        tone = young * (0.3 + 0.7 * f) + old * (0.7 - 0.7 * f)
        for side in (-1, 1):
            spread = rng.uniform(*look['spread'])
            angle = along + side * spread * (0.6 if edge_on else 1.0)
            canvas.leaf((x, y), angle, leaf_len * size * across, leaf_w * size,
                        tone * (0.9 + 0.2 * rng.random()), look['shape'], look['rough'],
                        0.2 + 0.8 * f, rng)
    # The tip: a last small pair folded up.
    tx, ty = points[-1]
    for side in (-1, 1):
        canvas.leaf((tx, ty), side * 0.3, leaf_len * 0.45 * scale, leaf_w * 0.4 * scale,
                    young, look['shape'], look['rough'], 1.0, rng)


def inside(canvas, look, rng):
    """Leaves over darker leaves: the clipped face between the sprigs. Drawn
    from the deepest up, each leaf lighter and higher than those under it,
    so the gaps between the top leaves are deep shade, never a surface.
    Wraps across and up, so it tiles."""
    old = np.array(srgb(look['old']))
    young = np.array(srgb(look['young']))
    leaf_len, leaf_w = look['leaf']
    size_px = canvas.n // SS
    area = (size_px / CELL) ** 2
    count = int(3400 * area * (40 / leaf_len) ** 1.5)
    # Dark pockets between the clumps: discs (wrapping) where only the deep
    # leaves are drawn, about 3 to 10 cm across on a 30 cm tile.
    pockets = [(rng.random() * size_px, rng.random() * size_px,
                size_px * (0.05 + 0.12 * rng.random() ** 1.5) / 2)
               for _ in range(look.get('pockets', 0))]

    def in_pocket(x, y):
        for cx, cy, r in pockets:
            dx = (x - cx + size_px / 2) % size_px - size_px / 2
            dy = (y - cy + size_px / 2) % size_px - size_px / 2
            if dx * dx + dy * dy < r * r:
                return 1.0 - math.sqrt(dx * dx + dy * dy) / r
        return 0.0

    for k in range(count):
        depth = k / count
        x, y = rng.random() * size_px, rng.random() * size_px
        pocket = in_pocket(x, y)
        # In a pocket only the deepest leaves, the edge a little higher.
        if pocket > 0.0 and depth > 0.12 + 0.35 * (1.0 - min(1.0, pocket * 2.5)):
            continue
        angle = rng.random() * math.tau
        size = 0.55 + 0.35 * rng.random()
        # Deep leaves near black, the top ones the sprigs' own green, a few
        # of the top ones new growth.
        shade = 0.22 + 0.78 * depth ** 1.5
        color = old + (young - old) * (0.5 * rng.random() * depth ** 3)
        if look.get('contrast'):
            # Each leaf its own tone: light and dark side by side.
            shade *= 0.6 + 0.55 * rng.random()
            color = old + (young - old) * rng.random() ** 0.7
        for wx in (-size_px, 0, size_px):
            for wy in (-size_px, 0, size_px):
                px, py = x + wx, y + wy
                if -leaf_len < px < size_px + leaf_len and -leaf_len < py < size_px + leaf_len:
                    canvas.leaf((px, py), angle, leaf_len * size, leaf_w * size,
                                color * shade, look['shape'], look['rough'] + 0.1,
                                depth, rng)
    # Occlusion by how deep each pixel's leaf lies.
    canvas.occl[:] = 0.5 + 0.5 * np.clip(canvas.height / 1.3, 0.0, 1.0)
    # Rough: a face of many small leaves at every angle scatters the sky
    # rather than mirroring it (smoother, the shell read as a grey sheen).
    canvas.rough[:] = 0.9


def even_out(rgb, across=0.2):
    """`rgb` (a tile that wraps) with its broad light and dark taken out,
    blurs `across` of the tile wide: what is left is leaf against leaf, so
    a face of many copies shows no grid from afar."""
    n = rgb.shape[0]
    f = np.fft.fftfreq(n)
    sigma = across * n / 2.0
    kernel = np.exp(-2.0 * (math.pi * sigma) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    lum = rgb.mean(axis=2)
    broad = np.real(np.fft.ifft2(np.fft.fft2(lum) * kernel))
    return np.clip(rgb * (lum.mean() / np.maximum(broad, 1e-3))[..., None], 0.0, 1.0)


# How dark the sides and the hollows are under the top: hedge/mod.rs
# `LookShape::side` and `DEEP` (the near copies' side and deep materials).
SIDE = {'privet': 0.8, 'boxwood': 0.72, 'yew': 0.92}
DEEP = 0.16


def far_atlas(name, sprigs, inside):
    """The simpler copies' atlas, one material for their inside and their
    sprigs (hedge/shell.rs `FAR_REGIONS`, `far_sprig_uv`): the four sprig
    cells shrunk into the top left quarter, each with a clear border; the
    inside's tile, at 256, in the middle of each other quarter, which is
    filled with it so mipmaps at the tile's edge run on into more of it
    (top right the top's, bottom left the sides', bottom right the
    hollows', each as dark as its near material). `sprigs` and `inside`
    are (colour, normal, ORM) float images; colour RGBA for the sprigs."""
    def resize(a, size):
        mode_8 = (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)
        im = Image.fromarray(mode_8)
        return np.asarray(im.resize((size, size), Image.LANCZOS), np.float32) / 255

    def quarter(tile):
        # The tile repeated so one copy of it sits at 128..384.
        k = np.arange(512)
        idx = (k - 128) % 256
        return tile[idx][:, idx]

    outs = []
    for which in range(3):
        cell = sprigs[which]
        channels = 4 if which == 0 else 3
        atlas = np.zeros((1024, 1024, channels), np.float32)
        if which == 1:
            atlas[..., :] = (0.5, 0.5, 1.0)
        for cy in range(2):
            for cx in range(2):
                part = cell[cy * 512:(cy + 1) * 512, cx * 512:(cx + 1) * 512]
                if which == 0:
                    # Shrink colour weighted by coverage, so the clear
                    # border's black doesn't creep into the leaves' edge.
                    a = part[..., 3:4]
                    rgb = resize(part[..., :3] * a, 192)
                    alpha = resize(a[..., 0], 192)[..., None]
                    small = np.concatenate([rgb / np.maximum(alpha, 1e-3), alpha], axis=2)
                    small[..., :3] = np.where(alpha > 0.02, small[..., :3], 0.0)
                else:
                    small = resize(part, 192)
                y, x = cy * 256 + 32, cx * 256 + 32
                atlas[y:y + 192, x:x + 192] = small
        if which == 2:
            # Matte: lit as a plain surface (not as a leaf, whose least
            # roughness keeps it from mirroring the sky edge-on), a glossy
            # sprig seen edge-on showed the sky as a bright dot.
            atlas[:512, :512, 1] = np.maximum(atlas[:512, :512, 1], 0.95)
        tile = resize(inside[which], 256)
        for (qy, qx), dark in (((0, 512), 1.0), ((512, 0), SIDE[name]), ((512, 512), DEEP)):
            q = quarter(tile)
            if which == 0:
                q = np.concatenate([q * dark, np.ones((512, 512, 1), np.float32)], axis=2)
            atlas[qy:qy + 512, qx:qx + 512] = q
        outs.append(atlas)
    return outs


def bake(name, look):
    rng = np.random.default_rng(7 + sum(map(ord, name)))
    atlas = np.zeros((SIZE, SIZE, 4), np.float32)
    normal = np.zeros((SIZE, SIZE, 3), np.float32)
    orm = np.zeros((SIZE, SIZE, 3), np.float32)
    # The youngest sprig lightest, then each older one darker.
    ages = (1.12, 1.0, 0.93, 0.84)
    for cell in range(4):
        cx, cy = (cell % 2) * CELL, (cell // 2) * CELL
        canvas = Canvas(CELL)
        # Two side shoots behind the leading one: a clipped hedge's face is
        # shoots cut back, each branching where it was cut.
        for side in (-1, 1):
            sprig(canvas, look, rng, CELL / 2 + side * 18, CELL - 6, 0.62 - 0.04 * cell,
                  lean=side * (0.35 + 0.2 * rng.random()), age=ages[cell])
        sprig(canvas, look, rng, CELL / 2, CELL - 6, 1.0 - 0.07 * cell, age=ages[cell])
        rgba, n, o = canvas.images()
        atlas[cy:cy + CELL, cx:cx + CELL] = rgba
        normal[cy:cy + CELL, cx:cx + CELL] = n
        orm[cy:cy + CELL, cx:cx + CELL] = o
    to8 = lambda a: (np.clip(a, 0.0, 1.0) * 255 + 0.5).astype(np.uint8)
    Image.fromarray(to8(atlas), 'RGBA').save(f'{out}/hedge_{name}.png', optimize=True)
    Image.fromarray(to8(normal * 0.5 + 0.5), 'RGB').save(f'{out}/hedge_{name}_normal.jpg', quality=90)
    Image.fromarray(to8(orm), 'RGB').save(f'{out}/hedge_{name}_orm.jpg', quality=90)
    canvas = Canvas(look.get('inside_size', CELL), srgb(look['inside']))
    inside(canvas, look, rng)
    rgba, n, o = canvas.images()
    if look.get('even'):
        rgba[..., :3] = even_out(rgba[..., :3])
    Image.fromarray(to8(rgba[..., :3]), 'RGB').save(f'{out}/hedge_{name}_inside.jpg', quality=90)
    Image.fromarray(to8(n * 0.5 + 0.5), 'RGB').save(f'{out}/hedge_{name}_inside_normal.jpg', quality=90)
    Image.fromarray(to8(o), 'RGB').save(f'{out}/hedge_{name}_inside_orm.jpg', quality=90)
    color, far_n, far_o = far_atlas(name, (atlas, normal * 0.5 + 0.5, orm),
                                    (rgba[..., :3], n * 0.5 + 0.5, o))
    Image.fromarray(to8(color), 'RGBA').save(f'{out}/hedge_{name}_far.png', optimize=True)
    Image.fromarray(to8(far_n), 'RGB').save(f'{out}/hedge_{name}_far_normal.jpg', quality=90)
    Image.fromarray(to8(far_o), 'RGB').save(f'{out}/hedge_{name}_far_orm.jpg', quality=90)
    print('wrote', name)


for name, look in LOOKS.items():
    bake(name, look)
