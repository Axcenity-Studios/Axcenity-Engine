"""Makes a garment's small separate pieces (a collar, its buttons) ride the
cloth under them when the body's shape changes.

MakeHuman's polo is five pieces: the shirt, a ribbed hem band, a turned
down collar and two buttons. Its clothes file fitted each corner to the
body on its own, so a build shape (`Masculine_Muscle_Down_Fat_Up` and the
rest), a frame or the neck's sliders moves the collar a centimetre or two
more or less than the shirt it lies on, while the collar lies under 1 cm
off it: on the default woman 36 of the collar's 174 corners went under
the shirt's neckline, which showed as a torn, jagged edge at the back of
the neck and collar points crumpled into the shoulders (Paul, 2026-12-29;
the coordinator saw it in the climb's pictures, 2026-12-31), and the
lower button sank half into the placket.

For each listed garment (`ITEMS`) each corner of every piece but the
largest rides the nearest point of the largest at rest (its triangle and
its place in it): every shape moves it as far as it moves that point and
turns its normal as that point's turns, so a piece keeps its place on the
shirt on every body. A piece that lies partly inside the shirt at rest (a
button) is lifted along the shirt's normal to `LIFT` off it. Pieces
larger than `MOST` corners (the polo's hem band, which hangs below the
shirt's edge) keep their own fit.

    python garment_pieces.py            (no Blender needed)
    python garment_pieces.py --check

It rewrites each garment's file in place and marks its mesh
(`extras.axcenity_garment_pieces`), so a second run changes nothing. Run
it after `wardrobe_shapes.py`, `garment_room.py` and `correctives.py`
(their shapes are what it makes the pieces follow), then
`../shipped_versions.py`.
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import wardrobe_shapes  # noqa: E402
from glb import Glb  # noqa: E402

ITEMS = ("wardrobe/polo-t-shirt/PoloTShirt.glb",)
# A piece of more corners than this keeps its own fit.
MOST = 200
# How far (metres) a piece's corners stand at least off the shirt at rest.
LIFT = 0.0008
# Corners nearer than this (metres) are one place (a texture seam splits
# a place into corners).
WELD = 1e-5
MARK, VERSION = "axcenity_garment_pieces", 1


def pieces(points, faces):
    """Each corner's piece (its index among the pieces joined by edges,
    corners at one place joined)."""
    keys = {}
    place = np.array([keys.setdefault(tuple(np.round(p / WELD).astype(np.int64)), len(keys)) for p in points])
    parent = np.arange(len(keys))

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for a, b, c in place[faces]:
        for x, y in ((a, b), (b, c)):
            rx, ry = root(x), root(y)
            if rx != ry:
                parent[rx] = ry
    roots = np.array([root(i) for i in range(len(keys))])
    _, piece = np.unique(roots[place], return_inverse=True)
    return piece


class Cloth(wardrobe_shapes.Skin):
    """The garment's largest piece at rest, for `bind` (as the skin is in
    `wardrobe_shapes`)."""

    def __init__(self, points, faces):  # noqa: D107 (no file to read)
        self.points, self.faces = points, faces
        self.touching = [[] for _ in range(len(points))]
        for index, corners in enumerate(faces):
            for corner in corners:
                self.touching[corner].append(index)

    def nearest_corners(self, points, count):
        used = np.unique(self.faces)
        out = np.zeros((len(points), count), dtype=np.int64)
        for start in range(0, len(points), 256):
            d = ((points[start:start + 256, None, :] - self.points[used][None]) ** 2).sum(axis=-1)
            out[start:start + 256] = used[np.argpartition(d, count, axis=1)[:, :count]]
        return out


def normals(points, faces):
    """Corner normals (triangle normals weighted by area, summed)."""
    face = np.cross(points[faces[:, 1]] - points[faces[:, 0]], points[faces[:, 2]] - points[faces[:, 0]])
    out = np.zeros_like(points)
    for i in range(3):
        np.add.at(out, faces[:, i], face)
    return out / (np.linalg.norm(out, axis=1, keepdims=True) + 1e-12)


def ride_file(path, check=False):
    """Does it to one garment file: (pieces changed, the largest change of
    a shape's move in mm), or None if it was done."""
    glb = Glb(path)
    if any((mesh.get("extras") or {}).get(MARK, 0) >= VERSION for mesh in glb.json["meshes"]):
        return None
    if check:
        return -1, -1.0
    most, changed = 0.0, 0
    for mesh in glb.json["meshes"]:
        for primitive in mesh["primitives"]:
            attributes = primitive["attributes"]
            points = wardrobe_shapes.read(glb, attributes["POSITION"]).astype(np.float64)
            faces = wardrobe_shapes.read(glb, primitive["indices"]).reshape(-1, 3).astype(np.int64)
            piece = pieces(points, faces)
            sizes = np.bincount(piece)
            largest = int(np.argmax(sizes))
            riders = np.nonzero((piece != largest) & (sizes[piece] <= MOST))[0]
            if len(riders) == 0:
                continue
            changed += len(set(piece[riders].tolist()))
            shirt = faces[(piece[faces] == largest).all(axis=1)]
            corners, weights = Cloth(points, shirt).bind(points[riders])
            under = (points[corners] * weights[:, :, None]).sum(axis=1)
            up = (normals(points, shirt)[corners] * weights[:, :, None]).sum(axis=1)
            up /= np.linalg.norm(up, axis=1, keepdims=True) + 1e-12
            # Each piece lifted as one, by what its deepest corner needs.
            height = ((points[riders] - under) * up).sum(axis=1)
            for p in set(piece[riders].tolist()):
                mine = piece[riders] == p
                lift = max(0.0, LIFT - float(height[mine].min()))
                if lift > 0.0:
                    points[riders[mine]] += up[mine] * lift
            if (points[riders] != wardrobe_shapes.read(glb, attributes["POSITION"])[riders]).any():
                attributes["POSITION"] = add_positions(glb, points.astype(np.float32))
            for target in primitive.get("targets", []):
                for key in ("POSITION", "NORMAL"):
                    if key not in target:
                        continue
                    moves = wardrobe_shapes.read(glb, target[key]).astype(np.float64)
                    carried = (moves[corners] * weights[:, :, None]).sum(axis=1)
                    if key == "POSITION":
                        most = max(most, float(np.linalg.norm(carried - moves[riders], axis=1).max()) * 1000)
                    moves[riders] = carried
                    keep = np.linalg.norm(moves, axis=1) > wardrobe_shapes.KEEP
                    target[key] = wardrobe_shapes.add_sparse(glb, moves, keep)
        mesh.setdefault("extras", {})[MARK] = VERSION
    glb.write(path)
    return changed, most


def add_positions(glb, points):
    """A new POSITION accessor (with its bounds) for `points`."""
    view = wardrobe_shapes.add_view(glb, points.tobytes())
    glb.json["accessors"].append({
        "bufferView": view, "componentType": 5126, "count": len(points), "type": "VEC3",
        "min": points.min(axis=0).tolist(), "max": points.max(axis=0).tolist(),
    })
    return len(glb.json["accessors"]) - 1


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder")
    parser.add_argument("--check", action="store_true", help="say what is still to do and change nothing")
    args = parser.parse_args()
    todo = False
    for item in ITEMS:
        done = ride_file(os.path.join(args.folder, item), check=args.check)
        if done is None:
            continue
        if done[0] < 0:
            todo = True
            print(f"garment pieces: {item}'s pieces keep their own fit")
            continue
        print(f"garment pieces: {item}: {done[0]} pieces ride the cloth, shapes changed by up to {done[1]:.0f} mm")
    if args.check and todo:
        sys.exit(1)


if __name__ == "__main__":
    main()
