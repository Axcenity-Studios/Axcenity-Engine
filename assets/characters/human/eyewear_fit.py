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
    for each of `FRAMES`, both moved by that shape."""
    parts = Glb(os.path.join(HERE, "HumanParts.glb"))
    found = {}
    for mesh in parts.json["meshes"]:
        if mesh.get("name") in ("Body", "Lashes"):
            primitive = mesh["primitives"][0]
            names = mesh.get("extras", {}).get("targetNames", [])
            points = read(parts, primitive["attributes"]["POSITION"]).astype(np.float64)
            moved = {frame: points + read(parts, primitive["targets"][names.index(frame)]["POSITION"])
                     for frame in FRAMES if frame in names}
            found[mesh["name"]] = (points, read(parts, primitive["indices"]).reshape(-1, 3).astype(np.int64), moved)
    return found["Body"], found["Lashes"]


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


def fit(points, triangles, skin, lashes, skin_triangles):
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
    # The arms: where one runs into the head (a tip that hooks down behind
    # the ear) or an ear, it is bent out to lie `ARM_CLEAR` off the skin.
    lift = 0.0
    for _ in range(3):
        lift = max(lift, bend_out(points, hinge, skin, skin_triangles))
    return need, lift


def seat(path, body, lashes):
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
    forward, out = fit(points, triangles, skin, lash_points, skin_triangles)
    writer = Writer(model)
    changed = forward > 1e-5 or out > 1e-5
    for frame in FRAMES:
        if frame not in names or frame not in skin_frames:
            continue
        target = primitive["targets"][names.index(frame)]
        moved = points + read(model, target["POSITION"])
        f, o = fit(moved, triangles, skin_frames[frame], lash_frames.get(frame, lash_points), skin_triangles)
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
    body, lashes = face()
    for name in sorted(os.listdir(folder)):
        item_path = next((os.path.join(folder, name, f) for f in os.listdir(os.path.join(folder, name))
                          if f.endswith(".item.json")), None) if os.path.isdir(os.path.join(folder, name)) else None
        if not item_path:
            continue
        with open(item_path, encoding="utf-8") as f:
            item = json.load(f)
        if item.get("slot") != "eyewear":
            continue
        forward, lift = seat(os.path.join(folder, name, item["model"]["file"]), body, lashes)
        print(f"eyewear_fit: {name}: forward {forward * 1000:.1f} mm, arms out {lift * 1000:.1f} mm")


if __name__ == "__main__":
    main()
