"""Seats the human base's glasses on its face: the bridge on the nose, the
lenses clear of the lashes, the arms still on the ears.

MPFB fits a pair (`wardrobe.py`) to MakeHuman's own base mesh, and the
engine's base face differs from it (its brows, lids, lashes and nose were
reshaped later: `brows.py`, `eyes.py`, `face_shapes.py`), so a pair can sit
a few millimetres into the face: the brow and the sides of the nose come
through the tops of the lenses, the lashes touch them. Each pair's front
(its frame and lenses) is brought forward until, seen from the front, the
skin under it is at least `SKIN_CLEAR` behind its back and the lashes at
least `LASH_CLEAR`; its arms bend to it, moved less toward their ends, so
they still rest on the ears. A pair already clear is left as it is, so the
step can run again.

    python -I eyewear_fit.py [<wardrobe folder>]

Run after `wardrobe.py` and before `pack_shapes.py` (it rewrites only the
pairs' corners, not their shapes). Made by the Axcenity Engine
contributors, and given away the same way (CC0 1.0).
"""

import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from pack_shapes import small_shape  # noqa: E402
from refine import Writer, read  # noqa: E402

#: How far behind a pair's back the skin under it and the lashes stay, and
#: how far off the head its arms lie (metres).
SKIN_CLEAR = 0.0015
LASH_CLEAR = 0.003
ARM_CLEAR = 0.001
#: How far along an arm a bend out of the head is spread (metres).
ARM_SPREAD = 0.02
#: An arm is tested at points this far apart along each of its edges, each
#: also this far below it and toward the head (metres): a corner test alone
#: let an edge run through the thin top of an ear.
EDGE_STEP = 0.0005
TOUCH = 0.0003
#: Over an ear: how far behind the ear's top a lift eases back off, and how
#: smooth a lift is along the arm (metres).
FADE = 0.012
SMOOTH = 0.002
#: A tip that ends less than `DROP_MIN` below the arm's line over the ear is
#: bent down behind the ear, by `DROP` at its end (metres).
DROP_MIN = 0.005
DROP = 0.014
#: A tip more than `SLIM` times as tall as the arm near the hinge, and well
#: over `TIP_HEIGHT` (a sleeve MPFB crumpled round MakeHuman's ear), is drawn
#: in to `TIP_HEIGHT` by `TIP_WIDTH`, carried on along the arm's line and bent
#: down by `TIP_DROP` over its last part behind the ear's top (metres). A tall
#: tip only behind the ear's middle is a hook, and is left.
SLIM = 3.0
TIP_HEIGHT = 0.002
TIP_WIDTH = 0.0015
TIP_DROP = 0.008
#: How far out a tip lowered onto the ear may move past the head (metres).
TIP_OUT = 0.002
#: The ears' corners: those a shape that moves the whole ear moves fully.
EAR_SHAPES = {1.0: "Face_Ear_Trans_Up_Left", -1.0: "Face_Ear_Trans_Up_Right"}
#: The pair's front: its corners within this of its foremost (metres).
FRONT_DEPTH = 0.02
#: The grid the pair's back is drawn on, seen from the front (metres).
CELL = 0.0003
#: The body's other frames a pair is seated on too, through its own copy of
#: the shape (the base is the masculine frame).
FRAMES = ("Frame_Feminine",)


def back_of(points, triangles):
    """The pair's back seen from the front: for each cell of a grid over
    its outline, the least depth (z) of its triangles there. (Given
    points as (x, z, y), its underside seen from below.)"""
    lo = points[:, :2].min(axis=0) - CELL
    hi = points[:, :2].max(axis=0) + CELL
    size = np.ceil((hi - lo) / CELL).astype(int) + 1
    back = np.full((size[1], size[0]), np.inf)
    for triangle in triangles:
        a, b, c = points[triangle]
        corner = np.floor((points[triangle, :2].min(axis=0) - lo) / CELL).astype(int)
        end = np.ceil((points[triangle, :2].max(axis=0) - lo) / CELL).astype(int)
        xs, ys = np.meshgrid(np.arange(corner[0], end[0] + 1), np.arange(corner[1], end[1] + 1))
        at = np.stack([xs.ravel() * CELL + lo[0], ys.ravel() * CELL + lo[1]], axis=1)
        edges = np.array([[b[0] - a[0], c[0] - a[0]], [b[1] - a[1], c[1] - a[1]]])
        if abs(np.linalg.det(edges)) < 1e-14:
            continue
        u, v = np.linalg.solve(edges, (at - a[:2]).T)
        inside = (u >= -0.02) & (v >= -0.02) & (u + v <= 1.02)
        depth = a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2])
        np.minimum.at(back, (ys.ravel()[inside], xs.ravel()[inside]), depth[inside])
    return lo, back


def ahead(points, lo, back):
    """How far each of `points` lies in front of the pair's back, where the
    pair is over it (within 5 cm behind it); -inf elsewhere."""
    cell = np.round((points[:, :2] - lo) / CELL).astype(int)
    out = np.full(len(points), -np.inf)
    over = (cell >= 0).all(axis=1) & (cell[:, 0] < back.shape[1]) & (cell[:, 1] < back.shape[0])
    index = np.nonzero(over)[0]
    depth = back[cell[index, 1], cell[index, 0]]
    near = np.isfinite(depth) & (points[index, 2] > depth - 0.05)
    out[index[near]] = points[index[near], 2] - depth[near]
    return out


def face():
    """The base's skin (its corners and triangles), its lashes' corners and,
    for each of `FRAMES`, both moved by that shape; and which skin corners
    are each ear's (by side: +1 is +x)."""
    parts = Glb(os.path.join(HERE, "HumanParts.glb"))
    found = {}
    ears = {}
    for mesh in parts.json["meshes"]:
        if mesh.get("name") in ("Body", "Lashes"):
            primitive = mesh["primitives"][0]
            names = mesh.get("extras", {}).get("targetNames", [])
            points = read(parts, primitive["attributes"]["POSITION"]).astype(np.float64)
            moved = {frame: points + read(parts, primitive["targets"][names.index(frame)]["POSITION"])
                     for frame in FRAMES if frame in names}
            found[mesh["name"]] = (points, read(parts, primitive["indices"]).reshape(-1, 3).astype(np.int64), moved)
            if mesh["name"] == "Body":
                for sign, shape in EAR_SHAPES.items():
                    move = np.linalg.norm(read(parts, primitive["targets"][names.index(shape)]["POSITION"]), axis=1)
                    ears[sign] = move > 0.9 * move.max()
    return found["Body"], found["Lashes"], ears


def crossings(origins, way, points, triangles):
    """For each origin, the distances along `way` (+1 or -1 on x, per origin)
    at which a ray from it crosses the surface (Moller-Trumbore)."""
    a, b, c = points[triangles[:, 0]], points[triangles[:, 1]], points[triangles[:, 2]]
    e1, e2 = b - a, c - a
    found = []
    for origin, sign in zip(origins, way):
        d = np.array([sign, 0.0, 0.0])
        h = np.cross(d, e2)
        det = np.einsum("ij,ij->i", e1, h)
        ok = np.abs(det) > 1e-12
        f = np.where(ok, 1.0 / np.where(ok, det, 1.0), 0.0)
        s = origin - a
        u = f * np.einsum("ij,ij->i", s, h)
        q = np.cross(s, e1)
        v = f * (q @ d)
        t = f * np.einsum("ij,ij->i", e2, q)
        hit = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0)
        found.append(np.sort(t[hit]))
    return found


def normals_of(points, triangles):
    """Each corner's normal: its triangles' area-weighted normals summed."""
    n = np.zeros_like(points)
    face = np.cross(points[triangles[:, 1]] - points[triangles[:, 0]], points[triangles[:, 2]] - points[triangles[:, 0]])
    for k in range(3):
        np.add.at(n, triangles[:, k], face)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def bend_out(points, hinge, skin, skin_triangles):
    """Bends the arms out of the head: each arm corner inside the skin (a
    ray from it crosses the skin an odd number of times both ways along x)
    goes to the nearest skin corner, `ARM_CLEAR` out along its normal, the
    move spread along the arm so it stays smooth. The most any corner
    moved (metres)."""
    arm = np.nonzero(points[:, 2] < hinge)[0]
    if not len(arm):
        return 0.0
    near = np.nonzero(np.abs(skin[:, 0]) > 0.04)[0]
    side = skin_triangles[np.isin(skin_triangles, near).all(axis=1)]
    out = np.where(points[arm, 0] >= 0.0, 1.0, -1.0)
    one = crossings(points[arm], out, skin, side)
    other = crossings(points[arm], -out, skin, side)
    inside = np.array([len(a) % 2 == 1 and len(b) % 2 == 1 for a, b in zip(one, other)])
    if not inside.any():
        return 0.0
    normals = normals_of(skin, skin_triangles)
    move = np.zeros((len(points), 3))
    for k in arm[inside]:
        nearest = near[np.argmin(np.linalg.norm(skin[near] - points[k], axis=1))]
        move[k] = skin[nearest] + normals[nearest] * ARM_CLEAR - points[k]
    # Spread: each arm corner takes the largest move of a corner within
    # `ARM_SPREAD` of it, eased off with distance.
    spread = np.zeros((len(points), 3))
    size = np.zeros(len(points))
    for k in arm[inside]:
        d = np.linalg.norm(points[arm] - points[k], axis=1)
        weight = np.clip(1.0 - d / ARM_SPREAD, 0.0, 1.0) ** 2
        candidate = move[k][None, :] * weight[:, None]
        larger = np.linalg.norm(candidate, axis=1) > size[arm]
        spread[arm[larger]] = candidate[larger]
        size[arm[larger]] = np.linalg.norm(candidate[larger], axis=1)
    points[arm] += spread[arm]
    return float(np.linalg.norm(move, axis=1).max())


class Side:
    """Which points are inside the skin on one side of the head (`sign`, +1
    for +x): a ray from a point out along x crosses that side's skin an odd
    number of times. Its triangles are kept by the cells of a grid on
    (y, z) they cover, as the ray keeps its y and z."""

    CELL = 0.004

    def __init__(self, skin, skin_triangles, sign):
        self.sign = sign
        keep = skin[:, 0] * sign > 0.04
        triangles = skin_triangles[keep[skin_triangles].all(axis=1)]
        self.a, self.b, self.c = (skin[triangles[:, k]] for k in range(3))
        lo = np.floor(np.minimum(np.minimum(self.a, self.b), self.c)[:, 1:] / self.CELL).astype(int)
        hi = np.floor(np.maximum(np.maximum(self.a, self.b), self.c)[:, 1:] / self.CELL).astype(int)
        self.grid = {}
        for k in range(len(triangles)):
            for i in range(lo[k, 0], hi[k, 0] + 1):
                for j in range(lo[k, 1], hi[k, 1] + 1):
                    self.grid.setdefault((i, j), []).append(k)

    def inside(self, q):
        out = np.zeros(len(q), bool)
        keys = np.floor(q[:, 1:] / self.CELL).astype(np.int64)
        order = np.lexsort((keys[:, 1], keys[:, 0]))
        cut = np.nonzero(np.any(np.diff(keys[order], axis=0) != 0, axis=1))[0] + 1
        for group in np.split(order, cut):
            ks = self.grid.get((int(keys[group[0], 0]), int(keys[group[0], 1])))
            if not ks:
                continue
            a, b, c = self.a[ks], self.b[ks], self.c[ks]
            p = q[group]
            e1, e2 = b - a, c - a
            det = e1[:, 1] * e2[:, 2] - e1[:, 2] * e2[:, 1]
            ok = np.abs(det) > 1e-14
            inv = np.where(ok, 1.0 / np.where(ok, det, 1.0), 0.0)
            s1 = p[:, None, 1] - a[None, :, 1]
            s2 = p[:, None, 2] - a[None, :, 2]
            u = (s1 * e2[None, :, 2] - s2 * e2[None, :, 1]) * inv
            v = (e1[None, :, 1] * s2 - e1[None, :, 2] * s1) * inv
            x = a[None, :, 0] + u * e1[None, :, 0] + v * e2[None, :, 0]
            hit = ok[None, :] & (u >= 0) & (v >= 0) & (u + v <= 1) & ((x - p[:, None, 0]) * self.sign > 0)
            out[group] = hit.sum(axis=1) % 2 == 1
        return out

    def touching(self, q):
        """Inside, or within `TOUCH` below or toward the head of it."""
        return self.inside(q) | self.inside(q - [0.0, TOUCH, 0.0]) | self.inside(q - [self.sign * TOUCH, 0.0, 0.0])


def edge_samples(points, triangles, arm):
    """Points along the edges of the triangles of `arm` (corner indices),
    `EDGE_STEP` apart, as (from, to, share): at points[from] + share *
    (points[to] - points[from]). The corners are among them."""
    mine = np.zeros(len(points), bool)
    mine[arm] = True
    t = triangles[mine[triangles].all(axis=1)]
    edges = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), axis=1), axis=0)
    ends, starts, shares = [arm], [arm], [np.zeros(len(arm))]
    for a, b in edges:
        n = int(np.linalg.norm(points[b] - points[a]) / EDGE_STEP)
        if n > 1:
            share = np.linspace(0.0, 1.0, n + 1)[1:-1]
            starts.append(np.full(len(share), a))
            ends.append(np.full(len(share), b))
            shares.append(share)
    return np.concatenate(starts), np.concatenate(ends), np.concatenate(shares)


def sampled(points, samples):
    a, b, share = samples
    return points[a] + share[:, None] * (points[b] - points[a])


def way_out(q, side, way):
    """How far along `way` each of `q` must go to stop touching the skin
    (up to 2 cm)."""
    need = np.full(len(q), 0.02)
    left = np.ones(len(q), bool)
    for d in np.arange(EDGE_STEP, 0.02, EDGE_STEP):
        if not left.any():
            break
        free = ~side.touching(q[left] + np.asarray(way) * d)
        index = np.nonzero(left)[0][free]
        need[index] = d
        left[index] = False
    return need


def ease(u):
    u = np.clip(u, 0.0, 1.0)
    return 0.5 - 0.5 * np.cos(np.pi * u)


def along(zs, places, sizes, hinge, behind):
    """A move along the arm (by depth z), smooth, nothing at the hinge,
    at least each of `sizes` at its place: in front of a place it grows
    from the hinge; behind it eases off over `FADE`. With `behind` (a tip
    behind the ear) it eases off over `FADE` both ways."""
    grid = np.arange(zs.min() - 0.01, hinge + EDGE_STEP, EDGE_STEP)
    raw = np.zeros(len(grid))
    for z, size, back in zip(places, sizes, behind):
        if back:
            weight = 1.0 - ease(np.abs(z - grid) / FADE)
        else:
            weight = np.where(grid >= z, np.clip((hinge - grid) / max(hinge - z, 1e-6), 0.0, 1.0),
                              1.0 - ease((z - grid) / FADE))
        raw = np.maximum(raw, size * weight)
    reach = int(round(6 * SMOOTH / EDGE_STEP)) // 2
    kernel = np.exp(-0.5 * (np.arange(-reach, reach + 1) * EDGE_STEP / SMOOTH) ** 2)
    smooth = np.convolve(np.concatenate([np.full(reach, raw[0]), raw, np.full(reach, raw[-1])]),
                         kernel / kernel.sum(), mode="valid")
    smooth *= np.clip((hinge - grid) / 0.004, 0.0, 1.0)
    return np.interp(zs, grid, np.maximum(smooth, 0.0))


def slim_tip(points, triangles, hinge, skin, skin_triangles, ear, sign):
    """Draws a crumpled tip on one arm (the side `sign`) in to the arm's
    own width and lays it along the arm's line, bending down behind the
    ear's top, then lowers the arm (turning it about the hinge) until it
    rests on the ear. Its corners (in `points`) change in place; the most
    any moved (metres)."""
    ear_points = skin[ear]
    arm = np.nonzero((points[:, 2] < hinge) & (points[:, 0] * sign > 0.0))[0]
    if not len(arm):
        return 0.0
    q = sampled(points, edge_samples(points, triangles, arm))
    bins = np.floor(q[:, 2] / 0.001)
    keys = np.unique(bins)
    z = np.array([q[bins == k, 2].mean() for k in keys])
    mid_y = np.array([0.5 * (q[bins == k, 1].min() + q[bins == k, 1].max()) for k in keys])
    mid_x = np.array([0.5 * (q[bins == k, 0].min() + q[bins == k, 0].max()) for k in keys])
    tall = np.array([np.ptp(q[bins == k, 1]) for k in keys])
    wide = np.array([np.ptp(q[bins == k, 0]) for k in keys])
    near = (z > hinge - 0.04) & (z < hinge - 0.005)
    if not near.any():
        return 0.0
    own = max(np.median(tall[near]), 1e-4)
    crumpled = (tall > SLIM * own) & (tall > 1.8 * TIP_HEIGHT)
    if not crumpled.any():
        return 0.0
    start = z[crumpled].max()
    if start < 0.5 * (ear_points[:, 2].min() + ear_points[:, 2].max()):
        return 0.0  # a hook behind the ear's top (the round pair's curl), not a sleeve over it
    wire = (z > start + 0.002) & (z < start + 0.03)
    if wire.sum() < 2:
        return 0.0
    line_y = np.polyfit(z[wire], mid_y[wire], 1)
    hold_x = np.polyval(np.polyfit(z[wire], mid_x[wire], 1), start)
    end = q[:, 2].min()
    bend = max(end, 0.5 * (ear_points[:, 2].min() + ear_points[:, 2].max()) - 0.01)
    order = np.argsort(z)
    at = points[arm, 2]
    my, mx = np.interp(at, z[order], mid_y[order]), np.interp(at, z[order], mid_x[order])
    ty, tx = np.interp(at, z[order], tall[order]), np.interp(at, z[order], wide[order])
    down = TIP_DROP * np.clip((bend - at) / max(bend - end, 1e-6), 0.0, 1.0) ** 1.5
    y = np.polyval(line_y, at) - down + (points[arm, 1] - my) * np.minimum(1.0, TIP_HEIGHT / np.maximum(ty, 1e-6))
    x = hold_x + (points[arm, 0] - mx) * np.minimum(1.0, TIP_WIDTH / np.maximum(tx, 1e-6))
    weight = ease((start + 0.004 - at) / 0.004)
    before = points[arm].copy()
    points[arm, 1] += weight * (y - points[arm, 1])
    points[arm, 0] += weight * (x - points[arm, 0])
    # Down onto the ear: as far as it goes without touching.
    samples = edge_samples(points, triangles, arm)
    side = Side(skin, skin_triangles, sign)
    lower = along(at, [end], [1.0], hinge, [False])
    rested = points.copy()
    for d in np.arange(EDGE_STEP, 0.012, EDGE_STEP):
        trial = points.copy()
        trial[arm, 1] -= d * lower
        q = sampled(trial, samples)
        bad = side.touching(q)
        if bad.any():
            # Where it meets the head beside the ear, it may move out a little.
            out = way_out(q[bad], side, (sign, 0.0, 0.0))
            if out.max() > TIP_OUT:
                break
            trial[arm, 0] += sign * along(at, q[bad, 2], out, hinge, [False] * int(bad.sum()))
            if side.touching(sampled(trial, samples)).any():
                break
        rested = trial
    points[arm] = rested[arm]
    return float(np.linalg.norm(points[arm] - before, axis=1).max())


def over_the_ear(points, triangles, hinge, skin, skin_triangles, ear, sign):
    """Lays one arm (the side `sign`) over its ear: where it runs into the
    ear's top or the head beside it, it is lifted over or moved out, the
    shorter way, smoothly from the hinge and easing back behind the ear;
    a tip that runs on flat or up behind the ear is bent down there. Its
    corners (in `points`) change in place; the most any moved (metres)."""
    arm = np.nonzero((points[:, 2] < hinge) & (points[:, 0] * sign > 0.0))[0]
    if not len(arm):
        return 0.0
    samples = edge_samples(points, triangles, arm)
    side = Side(skin, skin_triangles, sign)
    ears = skin[ear]
    start = points[arm].copy()
    q = sampled(points, samples)
    middle = 0.5 * (ears[:, 2].min() + ears[:, 2].max())
    line = np.median(q[np.abs(q[:, 2] - middle) < 0.008, 1])
    band = ears[(ears[:, 1] > line - 0.008) & (ears[:, 1] < line + 0.004)]
    back = band[:, 2].min() if len(band) else ears[:, 2].min()
    for _ in range(8):
        q = sampled(points, samples)
        bad = side.touching(q)
        if not bad.any():
            break
        q = q[bad]
        up = way_out(q, side, (0.0, 1.0, 0.0))
        out = way_out(q, side, (sign, 0.0, 0.0))
        behind = q[:, 2] < back - 0.003
        up[behind] = np.inf
        bins = np.round(q[:, 2] / 0.001)
        places, lifts, outs, tips = [], [], [], []
        for k in np.unique(bins):
            here = bins == k
            places.append(q[here, 2].mean())
            lifts.append(np.where(up[here] <= out[here], up[here], 0.0).max())
            outs.append(np.where(up[here] > out[here], out[here], 0.0).max())
            tips.append(bool(behind[here].all()))
        zs = points[arm, 2]
        points[arm, 1] += along(zs, places, lifts, hinge, [False] * len(places))
        points[arm, 0] += sign * along(zs, places, outs, hinge, tips)
    q = sampled(points, samples)
    end = q[:, 2].min()
    tip = q[q[:, 2] < end + 0.003, 1].mean()
    if end < back - 0.008 and line - tip < DROP_MIN:
        share = np.clip((back - points[arm, 2]) / (back - end), 0.0, 1.0)
        points[arm, 1] -= DROP * share**1.4
    return float(np.linalg.norm(points[arm] - start, axis=1).max())


def fit(points, triangles, skin, lashes, skin_triangles, ears):
    """Brings the pair's corners (`points`, changed in place) forward and its
    arms out of the head as far as they need; how far each (metres)."""
    foremost = points[:, 2].max()
    front = np.all(points[triangles][:, :, 2] > foremost - FRONT_DEPTH, axis=1)
    lo, back = back_of(points, triangles[front])
    need = max(0.0, ahead(skin, lo, back).max() + SKIN_CLEAR, ahead(lashes, lo, back).max() + LASH_CLEAR)
    hinge = foremost - FRONT_DEPTH
    if need > 1e-5:
        # The front moves whole; the arms less toward their ends, nothing at them.
        share = np.where(points[:, 2] > hinge, 1.0, np.clip(
            (points[:, 2] - points[:, 2].min()) / max(hinge - points[:, 2].min(), 1e-6), 0.0, 1.0))
        points[:, 2] += need * share
    # The arms: over the ears' tops and down behind them, then any corner
    # still in the head (a tip that hooks down behind the ear) bent out to
    # lie `ARM_CLEAR` off the skin.
    lift = 0.0
    for sign, ear in ears.items():
        lift = max(lift, slim_tip(points, triangles, hinge, skin, skin_triangles, ear, sign))
        lift = max(lift, over_the_ear(points, triangles, hinge, skin, skin_triangles, ear, sign))
    for _ in range(3):
        lift = max(lift, bend_out(points, hinge, skin, skin_triangles))
    return need, lift


def seat(path, body, lashes, ears):
    """Seats the pair in `path` on the base and on each of `FRAMES` (through
    its copy of that shape); how far it moved forward and its arms out at
    most (metres)."""
    skin, skin_triangles, skin_frames = body
    lash_points, _, lash_frames = lashes
    model = Glb(path)
    mesh = model.json["meshes"][0]
    primitive = mesh["primitives"][0]
    names = mesh.get("extras", {}).get("targetNames", [])
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    forward, out = fit(points, triangles, skin, lash_points, skin_triangles, ears)
    writer = Writer(model)
    changed = forward > 1e-5 or out > 1e-5
    for frame in FRAMES:
        if frame not in names or frame not in skin_frames:
            continue
        target = primitive["targets"][names.index(frame)]
        moved = points + read(model, target["POSITION"])
        f, o = fit(moved, triangles, skin_frames[frame], lash_frames.get(frame, lash_points), skin_triangles, ears)
        if f > 1e-5 or o > 1e-5:
            target["POSITION"] = small_shape(writer, moved - points)
            changed = True
        forward, out = max(forward, f), max(out, o)
    if not changed:
        return 0.0, 0.0
    primitive["attributes"]["POSITION"] = writer.dense(points, np.float32, bounds=True)
    writer.done()
    model.write(path)
    return forward, out


def main():
    folder = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "wardrobe")
    body, lashes, ears = face()
    for name in sorted(os.listdir(folder)):
        item_path = next((os.path.join(folder, name, f) for f in os.listdir(os.path.join(folder, name))
                          if f.endswith(".item.json")), None) if os.path.isdir(os.path.join(folder, name)) else None
        if not item_path:
            continue
        with open(item_path, encoding="utf-8") as f:
            item = json.load(f)
        if item.get("slot") != "eyewear":
            continue
        forward, lift = seat(os.path.join(folder, name, item["model"]["file"]), body, lashes, ears)
        print(f"eyewear_fit: {name}: forward {forward * 1000:.1f} mm, arms out {lift * 1000:.1f} mm")


if __name__ == "__main__":
    main()
