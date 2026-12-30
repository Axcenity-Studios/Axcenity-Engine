"""Rebuilds a hairstyle as layered hair cards over its MakeHuman mesh.

MakeHuman's hairstyles are shells: one surface with strands painted on it.
Where the shell is smooth (a short crop swept to one side, a braid's head)
it reads as a helmet; where it is cut into blades (the bobs, the long
hair) each blade reads as a slab (Paul, 2026-12-18: "The fit on the hair
models is fine so we could use them as templates and adjust the hair
itself to make it look more realistic"). This keeps the shell, fitted as
it is, as the hairstyle's cap, and lays strips of strands (cards) over it
in layers, each following the way the painting's strands run:

- **Where the cards go.** The shell's surface is sampled every
  `SPACING`. From a sample, a card's middle line is walked over the
  surface along the flow map (`axcenity_hair_flow`), turned so it runs
  away from the crown (the surface distance from the highest corner, as
  in `hair_detail.py`), for up to the hairstyle's `longest` card, part of
  it toward the root and the rest toward the tip. Where the walk leaves
  the shell (the hair's ends) the card goes on a few millimetres past it,
  so the ends are strands, not a cut edge. Cards are added where the
  shell is not covered yet (a card covers the samples within its
  half-width) until a layer covers its share: `LAYERS` of them, each
  higher over the shell, the outer ones narrower and sparser, so the
  outline breaks up. The braid's painting runs every way over the head,
  so there the strands run to where the braid starts (`gather`).
- **The atlas.** One 2048 picture for the cap and the cards (the
  material stays one `Hair` material, so the item's colour variants work
  as before): the shell's own maps, at half size, in the top left
  quarter, and `TILES` strips of drawn strands in the other three, each
  strip `TILE` texels wide and a quarter tall, strands running root to
  tip down it (the Hair model's default flow), each strand ending at its
  own length down its lower half (`TIPS_FROM`), so a card thins out to
  its tip, and gathered in clumps toward its tip. A
  card's tip is at its strip's bottom. Its colour, normal map (each
  strand a rounded ridge), data map (root to tip down the strip, a value
  per strand, streaks, darker strands underneath) and flow map follow
  `docs/rendering/hair.md`.
- **Fit.** Each card corner takes the joints, weights and every shape
  (`fit: shapes`) of the point of the shell it lies over, so the cards
  follow the body's sliders and the skeleton as the shell does; changes
  under `SHAPE_NOISE` are left out of the shapes.

    python hair_cards.py [--folder hair] [--only bob01]...   (numpy and Pillow, no Blender)

It takes about half a minute a hairstyle. The files grow from 6-10 MB to
9-19 MB, most of it the shapes (every card corner moves with nearly every
one of them).

Run it after `hair_detail.py` (it takes the shell's normal and data maps
from there), on the shells as `hair_detail.py` left them: it adds cards to
whatever mesh it finds. Only the hairstyles in `STYLES` are rebuilt; it
marks each (`extras.axcenity_hair_cards` on the material), so a second
run changes nothing. To build a new version, take the shells from before
the cards (`git show 12ee8b9c0:assets/characters/human/hair/<name>/<file>.glb`).
Version 2 (2026-12-24): cards without straight edges (`EDGE_SPREAD`,
`LATE_ROOTS`, `ROOT_WIDTH`).
"""

import argparse
import json
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from hair_detail import add_image, blur, crown_distance, image_of  # noqa: E402
from refine import Writer, read  # noqa: E402

FOLDER = "hair"
MARK, VERSION = "axcenity_hair_cards", 2
SEED = 20261219
#: The hairstyles rebuilt, and for each: a card's width and its longest
#: length (metres), and how long a strip of the atlas is taken to be (a
#: card shorter than that uses the strip's lower part, so it ends in the
#: strip's tips).
STYLES = {
    "bob01": {"width": 0.014, "longest": 0.13, "strip": 0.16},
    "bob02": {"width": 0.014, "longest": 0.13, "strip": 0.16},
    "long01": {"width": 0.016, "longest": 0.30, "strip": 0.34},
    "long01_soft_hairline": {"width": 0.016, "longest": 0.30, "strip": 0.34},
    "long01_wavy": {"width": 0.016, "longest": 0.30, "strip": 0.34},
    "long01_wavy_shoulder": {"width": 0.016, "longest": 0.2, "strip": 0.22},
    # The braid's painting runs every way over the head: its strands are
    # drawn toward where the braid starts at the nape instead (`gather`).
    "braid01": {"width": 0.012, "longest": 0.14, "strip": 0.16, "gather": (0.005, 1.565, -0.075)},
    "short03": {"width": 0.011, "longest": 0.07, "strip": 0.09},
    "short04": {"width": 0.011, "longest": 0.07, "strip": 0.09},
    "short04_receding": {"width": 0.011, "longest": 0.07, "strip": 0.09},
    "short04_swept_back": {"width": 0.011, "longest": 0.07, "strip": 0.09},
    # Margaret Toigo's bobs: the inverted ones are longer at the front.
    "bob_blunt": {"width": 0.014, "longest": 0.15, "strip": 0.18},
    "bob_blunt_bangs": {"width": 0.014, "longest": 0.15, "strip": 0.18},
    "bob_curled_under": {"width": 0.014, "longest": 0.15, "strip": 0.18},
    "bob_curled_under_bangs": {"width": 0.014, "longest": 0.15, "strip": 0.18},
    "bob_inverted": {"width": 0.014, "longest": 0.2, "strip": 0.22},
    "bob_inverted_bangs": {"width": 0.014, "longest": 0.2, "strip": 0.22},
}
#: The layers of cards: how high each lies over the shell (metres), its
#: width as a share of the hairstyle's, and the share of the shell it is
#: to cover.
LAYERS = (
    {"height": 0.0006, "width": 1.0, "cover": 0.95},
    {"height": 0.0022, "width": 0.85, "cover": 0.8},
    {"height": 0.0038, "width": 0.7, "cover": 0.5},
)
#: How far apart the shell's samples are, a step of a card's walk, and a
#: card's corners along it (metres).
SPACING = 0.0015
STEP = 0.0025
CORNER_EVERY = 4
#: How far past the shell's edge a card may run on (metres), and the most
#: a walk turns in one step before it stops (degrees).
PAST_THE_EDGE = 0.006
TURN = 55.0
#: A piece of a hairstyle wider than this (metres, side to side) lies
#: over the head (`gather`).
HEAD_PIECE = 0.12
#: A card is left out shorter than this (metres).
SHORTEST = 0.025
#: The atlas: its size, the strips' width (texels) and how many.
ATLAS = 2048
QUARTER = ATLAS // 2
TILE = 128
TILES = 3 * (QUARTER // TILE)
#: Where in a strip its strands end: spread down its last part, so a card
#: thins out toward its tip rather than ending in a line.
TIPS_FROM = 0.5
#: How a strip's strands are spread so a card has no straight edge (PC
#: pictures, 2026-12-24: once the highlight lay on the right side, bob02's
#: crown showed its cards as light rectangles): fewer toward the strip's
#: sides (a strand's place across it is drawn from a beta(EDGE_SPREAD,
#: EDGE_SPREAD), so its sides are a few strands, not a cut), and this
#: share of them starting anywhere down the strip's upper `ROOTS_DOWN`, so
#: a card that starts partway down (a short one) begins with a few strands.
EDGE_SPREAD = 1.8
LATE_ROOTS, ROOTS_DOWN = 0.35, 0.6
#: A card narrows to this share of its width at its root, over the first
#: `ROOT_TAPER` of its length, so its root end is a point, not a cut.
ROOT_WIDTH, ROOT_TAPER = 0.25, 0.2
#: The colour the strands are drawn in: `hair.py`'s `AUTHORED` (the colour
#: every hairstyle's texture is brought to, so the variants mean the same)
#: and how far each strand's own shade may differ from it.
AUTHORED = (0.283, 0.203, 0.137)
SHADES = (0.72, 1.25)
#: A shape's change smaller than this is left out of the cards (metres).
#: (The shapes are most of a file: every card corner moves with nearly
#: every one of them.)
SHAPE_NOISE = 3e-4
JPEG_QUALITY = 92


# ---------------------------------------------------------------- the shell


class Shell:
    """The hairstyle's MakeHuman mesh, sampled: each sample's place, its
    normal turned away from the head, the way the strands run there
    (toward the tip) and where in the texture it is."""

    def __init__(self, model, rng, gather=None):
        primitive = model.json["meshes"][0]["primitives"][0]
        material = model.json["materials"][primitive.get("material", 0)]
        self.points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
        self.normals = read(model, primitive["attributes"]["NORMAL"]).astype(np.float64)
        self.uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
        self.triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
        colour = image_of(model, material["pbrMetallicRoughness"]["baseColorTexture"]["index"]).convert("RGBA")
        flow = image_of(model, material["extras"]["axcenity_hair_flow"]["index"]).convert("RGB")
        self.alpha = np.asarray(colour, dtype=np.float32)[..., 3] / 255.0
        flow = np.asarray(flow.resize(colour.size), dtype=np.float64) / 255.0
        self.flow = flow[..., :2] * 2.0 - 1.0

        p = self.points[self.triangles]
        t = self.uvs[self.triangles]
        e1, e2 = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]
        cross = np.cross(e1, e2)
        area = 0.5 * np.linalg.norm(cross, axis=1)
        face_normal = cross / np.maximum(2.0 * area[:, None], 1e-12)
        # Each triangle's change of place along U and along V.
        d1, d2 = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
        det = d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]
        det = np.where(np.abs(det) < 1e-12, 1e-12, det)
        along_u = (e1 * d2[:, 1:2] - e2 * d1[:, 1:2]) / det[:, None]
        along_v = (e2 * d1[:, 0:1] - e1 * d2[:, 0:1]) / det[:, None]
        # The way away from the crown over each triangle.
        crown = crown_distance(self.points, self.triangles)
        c = crown[self.triangles]
        away = (c[:, 0:1] * np.cross(face_normal, p[:, 2] - p[:, 1])
                + c[:, 1:2] * np.cross(face_normal, p[:, 0] - p[:, 2])
                + c[:, 2:3] * np.cross(face_normal, p[:, 1] - p[:, 0]))
        self.crown_most = max(crown.max(), 1e-6)

        # Samples, spread evenly over the surface, kept where there is hair.
        count = int(area.sum() / SPACING ** 2)
        tri = rng.choice(len(area), count, p=area / area.sum())
        s, r = np.sqrt(rng.random(count)), rng.random(count)
        bary = np.stack([1.0 - s, s * (1.0 - r), s * r], axis=1)
        uv = (t[tri] * bary[..., None]).sum(axis=1)
        size = self.alpha.shape[0]
        col = np.clip((uv[:, 0] * size).astype(np.int64), 0, size - 1)
        row = np.clip((uv[:, 1] * size).astype(np.int64), 0, size - 1)
        keep = self.alpha[row, col] > 0.5
        self.tri, self.bary, self.uv = tri[keep], bary[keep], uv[keep]
        col, row = col[keep], row[keep]
        self.place = (p[self.tri] * self.bary[..., None]).sum(axis=1)
        normal = (self.normals[self.triangles[self.tri]] * self.bary[..., None]).sum(axis=1)
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
        normal *= np.sign(np.einsum("ij,ij->i", normal, self.place - head_middle(self.place)))[:, None] + 1e-9
        self.normal = normal / np.linalg.norm(normal, axis=1, keepdims=True)
        f = self.flow[row, col]
        way = f[:, 0:1] * along_u[self.tri] + f[:, 1:2] * along_v[self.tri]
        way -= self.normal * np.einsum("ij,ij->i", way, self.normal)[:, None]
        length = np.linalg.norm(way, axis=1)
        down = away[self.tri] - self.normal * np.einsum("ij,ij->i", away[self.tri], self.normal)[:, None]
        down /= np.maximum(np.linalg.norm(down, axis=1, keepdims=True), 1e-9)
        # Where the flow map says little, the strands run away from the crown.
        way = np.where(length[:, None] > 1e-9, way / np.maximum(length[:, None], 1e-12), down)
        way *= np.where(np.einsum("ij,ij->i", way, down) < 0.0, -1.0, 1.0)[:, None]
        if gather is not None:
            # On the pieces lying over the head (wider than `HEAD_PIECE`), the
            # strands run to the gathering point.
            over_head = head_pieces(self.points, self.triangles)[self.tri]
            to = np.asarray(gather) - self.place
            to -= self.normal * np.einsum("ij,ij->i", to, self.normal)[:, None]
            to /= np.maximum(np.linalg.norm(to, axis=1, keepdims=True), 1e-9)
            way = np.where(over_head[:, None], to, way)
        self.way = way
        self.crown = (crown[self.triangles[self.tri]] * self.bary).sum(axis=1)
        self.near = Near(self.place)


def head_pieces(points, triangles):
    """Whether each triangle is on a piece of the mesh (corners joined by
    triangles, welded by place) wider than `HEAD_PIECE` across: one lying
    over the head, not a braid's or a ponytail's own."""
    keys = np.round(points * 1e5).astype(np.int64)
    place = np.unique(keys, axis=0, return_inverse=True)[1].reshape(-1)
    parent = np.arange(place.max() + 1)

    def top(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    for a, b, c in place[triangles]:
        ra, rb, rc = top(a), top(b), top(c)
        parent[rb] = ra
        parent[rc] = ra
    piece = np.array([top(a) for a in place])
    wide = {}
    for p in np.unique(piece):
        xs = points[piece == p, 0]
        wide[p] = xs.max() - xs.min() > HEAD_PIECE
    return np.array([wide[p] for p in piece[triangles[:, 0]]])


def head_middle(points):
    """The point each place is "outward" from: the head's middle, or below
    it the middle of the neck and back."""
    middle = np.zeros_like(points)
    middle[:, 1] = np.clip(points[:, 1], 1.0, 1.655)
    middle[:, 2] = np.where(points[:, 1] > 1.655, 0.015, 0.0)
    return middle


class Near:
    """Nearest sample to each of many points, through a grid of cells."""

    CELL = 0.006

    def __init__(self, places):
        self.places = places
        key = self.key(np.floor(places / self.CELL).astype(np.int64))
        self.order = np.argsort(key, kind="stable")
        self.sorted = key[self.order]
        self.most = int(np.unique(self.sorted, return_counts=True)[1].max())

    @staticmethod
    def key(cell):
        cell = cell + 512
        return (cell[..., 0] * 1024 + cell[..., 1]) * 1024 + cell[..., 2]

    def __call__(self, points):
        base = np.floor(points / self.CELL).astype(np.int64)
        best = np.full(len(points), np.inf)
        found = np.zeros(len(points), dtype=np.int64)
        last = len(self.order) - 1
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                for dz in (-1, 0, 1):
                    key = self.key(base + np.array([dx, dy, dz]))
                    lo = np.searchsorted(self.sorted, key, "left")
                    hi = np.searchsorted(self.sorted, key, "right")
                    for k in range(self.most):
                        at = lo + k
                        inside = at < hi
                        if not inside.any():
                            break
                        index = self.order[np.minimum(at, last)]
                        d = np.linalg.norm(self.places[index] - points, axis=1)
                        better = inside & (d < best)
                        best[better] = d[better]
                        found[better] = index[better]
        return found, best

    def within(self, points, radius):
        """Every sample within `radius` of any of `points` (radius at most
        a cell)."""
        base = np.floor(points / self.CELL).astype(np.int64)
        hits = []
        last = len(self.order) - 1
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                for dz in (-1, 0, 1):
                    key = self.key(base + np.array([dx, dy, dz]))
                    lo = np.searchsorted(self.sorted, key, "left")
                    hi = np.searchsorted(self.sorted, key, "right")
                    for k in range(self.most):
                        at = lo + k
                        inside = at < hi
                        if not inside.any():
                            break
                        index = self.order[np.minimum(at, last)]
                        d = np.linalg.norm(self.places[index] - points, axis=1)
                        hits.append(index[inside & (d < radius)])
        return np.unique(np.concatenate(hits))


# ---------------------------------------------------------------- the cards


def walk(shell, start, way, steps, sign):
    """Walks from the samples `start` over the shell `steps` steps toward
    the tips (`sign` 1) or the roots (-1). Returns the places (steps+1, n,
    3), the sample under each, how many steps each walk lasted, and
    whether it ended by leaving the shell (the hair's end)."""
    n = len(start)
    place = shell.place[start].copy()
    heading = sign * way.copy()
    places = [place.copy()]
    under = [start.copy()]
    lasted = np.zeros(n, dtype=np.int64)
    off_edge = np.zeros(n, dtype=bool)
    going = np.ones(n, dtype=bool)
    turn = np.cos(np.radians(TURN))
    for step in range(steps):
        target = place + STEP * heading
        index, distance = shell.near(target)
        left = going & (distance > 0.003)
        off_edge |= left
        going &= ~left
        new = sign * shell.way[index]
        new *= np.where(np.einsum("ij,ij->i", new, heading) < 0.0, -1.0, 1.0)[:, None]
        going &= np.einsum("ij,ij->i", new, heading) > turn
        normal = shell.normal[index]
        target -= normal * np.einsum("ij,ij->i", target - shell.place[index], normal)[:, None]
        heading = np.where(going[:, None], 0.45 * heading + 0.55 * new, heading)
        heading /= np.maximum(np.linalg.norm(heading, axis=1, keepdims=True), 1e-9)
        place = np.where(going[:, None], target, place)
        lasted += going
        places.append(place.copy())
        under.append(np.where(going, index, under[-1]))
    return np.stack(places), np.stack(under), lasted, off_edge


def cards_for_layer(shell, style, layer, rng):
    """Cards over the shell until the layer covers its share of it: each
    (places along its middle, root first; the sample under each; width)."""
    width = style["width"] * layer["width"]
    steps = int(style["longest"] / STEP)
    covered = np.zeros(len(shell.place), dtype=bool)
    cards = []
    for _ in range(80):
        if covered.mean() >= layer["cover"]:
            break
        free = np.nonzero(~covered)[0]
        start = rng.choice(free, min(len(free), 60), replace=False)
        rootward = (rng.random(len(start)) * 0.6 * steps).astype(np.int64)
        back, back_under, back_lasted, _ = walk(shell, start, shell.way[start], steps, -1.0)
        ahead, ahead_under, ahead_lasted, ahead_edge = walk(shell, start, shell.way[start], steps, 1.0)
        for k in range(len(start)):
            if covered[start[k]]:
                continue  # covered by a card of this batch already
            b = min(back_lasted[k], rootward[k])
            a = min(ahead_lasted[k], steps - b)
            places = np.concatenate([back[b:0:-1, k], ahead[: a + 1, k]])
            under = np.concatenate([back_under[b:0:-1, k], ahead_under[: a + 1, k]])
            if np.linalg.norm(np.diff(places, axis=0), axis=1).sum() < SHORTEST:
                covered[start[k]] = True
                continue
            # The shell under the card is covered.
            covered[shell.near.within(places, min(width * 0.45, Near.CELL))] = True
            if ahead_edge[k] and a == ahead_lasted[k]:
                # Run on past the shell's edge, straight on.
                last = places[-1] - places[-2]
                last /= max(np.linalg.norm(last), 1e-9)
                more = int(rng.uniform(0.3, 1.0) * PAST_THE_EDGE / STEP) + 1
                extra = places[-1] + last * STEP * np.arange(1, more + 1)[:, None]
                places = np.concatenate([places, extra])
                under = np.concatenate([under, np.full(more, under[-1])])
            keep = np.unique(np.concatenate([np.arange(0, len(places), CORNER_EVERY), [len(places) - 1]]))
            cards.append((places[keep], under[keep], width))
    return cards, float(covered.mean())


def ribbons(shell, cards, layers_of, style, rng):
    """The cards' corners and triangles: places, normals, texture places
    and the sample each corner lies over."""
    places, normals, uvs, unders, triangles = [], [], [], [], []
    tile_w = TILE / ATLAS
    tile_h = QUARTER / ATLAS
    margin_u = 2.0 / ATLAS
    for (middle, under, width), layer in zip(cards, layers_of):
        count = len(middle)
        normal = shell.normal[under]
        heading = np.gradient(middle, axis=0)
        heading /= np.maximum(np.linalg.norm(heading, axis=1, keepdims=True), 1e-9)
        across = np.cross(normal, heading)
        across /= np.maximum(np.linalg.norm(across, axis=1, keepdims=True), 1e-9)
        normal = np.cross(heading, across)
        run = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(middle, axis=0), axis=1))])
        length = run[-1]
        share = run / max(length, 1e-9)
        # Narrower toward the tip; the outer layers lift a little there.
        rooted = ROOT_WIDTH + (1.0 - ROOT_WIDTH) * np.clip(share / ROOT_TAPER, 0.0, 1.0) ** 0.5
        half = 0.5 * width * ((1.0 - 0.3 * share) * rooted)[:, None]
        lift = (layer["height"] + rng.uniform(-0.0003, 0.0003) + 0.0012 * share * (layer["height"] > 0.002))[:, None]
        centre = middle + normal * lift
        first = sum(len(p) for p in places)
        places.append(np.concatenate([centre + across * half, centre - across * half]))
        normals.append(np.concatenate([normal, normal]))
        unders.append(np.concatenate([under, under]))
        tile = rng.integers(TILES)
        quarter, slot = 1 + tile // (QUARTER // TILE), tile % (QUARTER // TILE)
        u0 = (quarter % 2) * 0.5 + slot * tile_w + margin_u
        u1 = u0 + tile_w - 2.0 * margin_u
        top = (quarter // 2) * 0.5
        bottom = top + tile_h * (1.0 - 1.0 / QUARTER)
        reach = min(1.0, length / style["strip"]) * (tile_h - 2.0 / ATLAS)
        if rng.random() < 0.5:
            u0, u1 = u1, u0
        v = bottom - reach * (1.0 - share)
        uvs.append(np.concatenate([np.stack([np.full(count, u0), v], 1), np.stack([np.full(count, u1), v], 1)]))
        left = first + np.arange(count)
        right = left + count
        a, b, c, d = left[:-1], right[:-1], left[1:], right[1:]
        triangles.append(np.concatenate([np.stack([a, b, c], 1), np.stack([b, d, c], 1)]))
    return (np.concatenate(places), np.concatenate(normals), np.concatenate(uvs), np.concatenate(unders),
            np.concatenate(triangles))


# ---------------------------------------------------------------- the atlas


def strip(rng):
    """One strip of strands, TILE wide and QUARTER tall, root at the top:
    (colour RGB, alpha, height for the relief, data RGBA)."""
    h, w = QUARTER, TILE
    rows = np.arange(h, dtype=np.float32)[:, None] / h
    cols = np.arange(w, dtype=np.float32)[None, :]
    alpha = np.zeros((h, w), np.float32)
    height = np.zeros((h, w), np.float32)
    shade = np.ones((h, w), np.float32)
    value = np.zeros((h, w), np.float32)
    streak = np.zeros((h, w), np.float32)
    shadow = np.ones((h, w), np.float32)
    clumps = rng.uniform(8, w - 8, rng.integers(3, 6))
    count = int(rng.integers(55, 85))
    for k in range(count):
        x0 = 4 + (w - 8) * rng.beta(EDGE_SPREAD, EDGE_SPREAD)
        to = clumps[np.argmin(np.abs(clumps - x0))]
        pull = rng.uniform(0.25, 0.75)
        wave = rng.uniform(0.0, 2.0)
        period = rng.uniform(0.3, 0.9)
        phase = rng.uniform(0, 2 * np.pi)
        x = x0 + (to - x0) * pull * rows ** 1.6 + wave * np.sin(2 * np.pi * rows / period + phase)
        width = rng.uniform(1.0, 2.2)
        root = rng.uniform(0.0, 0.05) if rng.random() > LATE_ROOTS else rng.uniform(0.05, ROOTS_DOWN)
        tip = 1.0 - (1.0 - TIPS_FROM) * rng.random() ** 1.5
        along = np.clip((rows - root) / max(tip - root, 1e-3), 0.0, 1.0)
        half = 0.5 * width * np.clip((1.0 - along) / 0.15, 0.25, 1.0)
        distance = np.abs(cols - x)
        cover = np.clip(half + 0.5 - distance, 0.0, 1.0) * ((rows >= root) & (rows <= tip))
        ridge = np.sqrt(np.clip(1.0 - (distance / np.maximum(half, 0.3)) ** 2, 0.0, 1.0)) * width * 0.5
        top = cover > alpha * 0.5
        alpha = np.maximum(alpha, cover)
        height = np.where(top, ridge, height)
        shade = np.where(top, rng.uniform(*SHADES), shade)
        value = np.where(top, rng.random(), value)
        streak = np.where(top, float(rng.random() < 0.08), streak)
        # Strands drawn later lie on top: the earlier ones are shaded.
        shadow = np.where(top, 0.7 + 0.3 * k / count, shadow)
    colour = np.clip(np.array(AUTHORED, np.float32)[None, None, :] * shade[..., None], 0.0, 1.0)
    data = np.stack([np.broadcast_to(rows, (h, w)), value, streak, shadow], axis=-1)
    return colour, alpha, height, data


def atlas(shell_model, rng):
    """The atlas's four maps (colour RGBA, normal RGB, data RGBA, flow RGB)
    as 8-bit pictures: the shell's own maps shrunk into the top left
    quarter, the strips in the rest."""
    material = shell_model.json["materials"][0]
    extras = material["extras"]

    def quarter_of(index, mode):
        return np.asarray(image_of(shell_model, index).convert(mode).resize((QUARTER, QUARTER), Image.LANCZOS),
                          dtype=np.uint8)

    colour = np.zeros((ATLAS, ATLAS, 4), np.uint8)
    normal = np.zeros((ATLAS, ATLAS, 3), np.uint8)
    data = np.zeros((ATLAS, ATLAS, 4), np.uint8)
    # The strips' flow is the default one: down the strip.
    flow = np.zeros((ATLAS, ATLAS, 3), np.uint8)
    flow[..., 0], flow[..., 1] = 128, 255
    colour[:QUARTER, :QUARTER] = quarter_of(material["pbrMetallicRoughness"]["baseColorTexture"]["index"], "RGBA")
    normal[:QUARTER, :QUARTER] = quarter_of(material["normalTexture"]["index"], "RGB")
    data[:QUARTER, :QUARTER] = quarter_of(extras["axcenity_hair_data"]["index"], "RGBA")
    flow[:QUARTER, :QUARTER] = quarter_of(extras["axcenity_hair_flow"]["index"], "RGB")
    per_row = QUARTER // TILE
    for tile in range(TILES):
        quarter, slot = 1 + tile // per_row, tile % per_row
        y0, x0 = (quarter // 2) * QUARTER, (quarter % 2) * QUARTER + slot * TILE
        c, a, h, d = strip(rng)
        gx = np.zeros_like(h)
        gy = np.zeros_like(h)
        gx[:, 1:-1] = (h[:, 2:] - h[:, :-2]) * 0.5
        gy[1:-1, :] = (h[2:, :] - h[:-2, :]) * 0.5
        n = np.stack([-gx, gy, np.ones_like(h)], axis=-1)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        colour[y0:y0 + QUARTER, x0:x0 + TILE] = np.round(np.dstack([c, a]) * 255).astype(np.uint8)
        normal[y0:y0 + QUARTER, x0:x0 + TILE] = np.round((n * 0.5 + 0.5) * 255).astype(np.uint8)
        data[y0:y0 + QUARTER, x0:x0 + TILE] = np.round(d * 255).astype(np.uint8)
    return colour, normal, data, flow


# ---------------------------------------------------------------- the file


def rebuild(path, style, rng):
    model = Glb(path)
    material = model.json["materials"][0]
    extras = material.setdefault("extras", {})
    if extras.get(MARK, 0) >= VERSION:
        return None
    if not extras.get("axcenity_hair_detail"):
        raise ValueError(f"{path}: run hair_detail.py first")
    primitive = model.json["meshes"][0]["primitives"][0]
    shell = Shell(model, rng, style.get("gather"))

    cards, layers_of, covered = [], [], []
    for layer in LAYERS:
        made, share = cards_for_layer(shell, style, layer, rng)
        cards += made
        layers_of += [layer] * len(made)
        covered.append(round(share, 3))
    places, normals, uvs, under, triangles = ribbons(shell, cards, layers_of, style, rng)

    # What each card corner takes from the shell: the mix of the three
    # corners of the triangle under it.
    corners = shell.triangles[shell.tri[under]]
    bary = shell.bary[under]
    joints = read(model, primitive["attributes"]["JOINTS_0"]).astype(np.int64)
    weights = read(model, primitive["attributes"]["WEIGHTS_0"]).astype(np.float64)
    every = np.zeros((len(places), int(joints.max()) + 1))
    for k in range(3):
        for slot in range(joints.shape[1]):
            np.add.at(every, (np.arange(len(places)), joints[corners[:, k], slot]),
                      bary[:, k] * weights[corners[:, k], slot])
    card_joints = np.argsort(-every, axis=1)[:, :4]
    card_weights = np.take_along_axis(every, card_joints, axis=1)
    card_weights /= np.maximum(card_weights.sum(axis=1, keepdims=True), 1e-9)

    shell_count = len(shell.points)
    write = Writer(model)
    attributes = {
        "POSITION": write.dense(np.concatenate([shell.points, places]), np.float32, bounds=True),
        "NORMAL": write.dense(np.concatenate([shell.normals, normals]), np.float32),
        "TEXCOORD_0": write.dense(np.concatenate([np.clip(shell.uvs, 0.002, 0.998) * 0.5, uvs]), np.float32),
        "JOINTS_0": write.dense(np.concatenate([joints, card_joints]), np.uint16),
        "WEIGHTS_0": write.dense(np.concatenate([weights, card_weights]), np.float32),
    }
    every_triangle = np.concatenate([shell.triangles, triangles + shell_count])
    kind = np.uint16 if shell_count + len(places) < 65536 else np.uint32
    indices = write.dense(every_triangle.reshape(-1), kind, target=34963)
    targets = []
    for target in primitive.get("targets", []):
        delta = read(model, target["POSITION"]).astype(np.float64)
        moved = (delta[corners] * bary[..., None]).sum(axis=1)
        targets.append({"POSITION": write.delta(np.concatenate([delta, moved]), SHAPE_NOISE, bounds=True)})

    colour, normal, data, flow = atlas(model, rng)
    binary = write.bin
    textures = {
        "colour": add_image(model, Image.fromarray(colour, "RGBA"), "Hair_Colour", binary),
        "normal": add_image(model, Image.fromarray(normal, "RGB"), "Hair_Normal", binary, jpeg=True),
        "data": add_image(model, Image.fromarray(data, "RGBA").resize((QUARTER, QUARTER), Image.LANCZOS),
                          "Hair_Data", binary),
        "flow": add_image(model, Image.fromarray(flow, "RGB"), "Hair_Flow", binary, jpeg=True),
    }
    write.done()
    primitive["attributes"] = attributes
    primitive["indices"] = indices
    if targets:
        primitive["targets"] = targets
    material["pbrMetallicRoughness"]["baseColorTexture"] = {"index": textures["colour"]}
    material["normalTexture"] = {"index": textures["normal"]}
    extras["axcenity_hair_data"] = {"index": textures["data"]}
    extras["axcenity_hair_flow"] = {"index": textures["flow"]}
    extras[MARK] = VERSION
    report = {"cards": len(cards), "corners": int(len(places)), "triangles": int(len(triangles)),
              "covered": covered, "bytes": model.write(path)}
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=os.path.join(HERE, FOLDER))
    parser.add_argument("--only", action="append", help="only hairstyles whose folder has this in its name")
    args = parser.parse_args()
    for name in sorted(STYLES):
        folder = os.path.join(args.folder, name)
        if not os.path.isdir(folder) or (args.only and not any(o in name for o in args.only)):
            continue
        rng = np.random.default_rng([SEED, sum(name.encode())])
        for file in sorted(os.listdir(folder)):
            if file.endswith(".glb"):
                report = rebuild(os.path.join(folder, file), STYLES[name], rng)
                print(f"hair_cards: {name}/{file}:", "already done" if report is None else json.dumps(report))


if __name__ == "__main__":
    main()
