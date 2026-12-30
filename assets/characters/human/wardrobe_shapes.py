"""Gives the human wardrobe's garments the shapes of the body's own sliders
past its build (`body.py`) and of the bust's size and firmness, without MakeHuman's clothes files: most of
the garments came from community packs this repository doesn't hold, so
`wardrobe.py` can't fit them again. Plain Python and NumPy; run it after
`build.py`:

    python -I assets/characters/human/wardrobe_shapes.py [--folder <built folder>]

Each corner of a garment rides the nearest point of the body's skin at
rest (the skin's triangle under it and the point's place in that
triangle), and a body shape moves it as far as it moves that point; its
normals turn as the skin's there do. A shape that moves no corner of the
garment `LEAST` far isn't written. What a garment had already (its fit to
the frames, the build and the face, by MakeHuman's own clothes file) is
kept as it is, and a garment's earlier body shapes are replaced, so this
runs again after every build.

Measured against MPFB's own fit of three of MakeHuman's outfits
(2026-11-30, `wardrobe.py` on the system assets): 99 % of a garment's
corners within 2 mm of it for a typical slider; up to 3 cm where
MakeHuman's clothes file ties cloth to both sides of a hollow (between
the breasts, between the thighs), which follows its own side of the skin
here, so it keeps its distance from the skin where MakeHuman's clothes
would sink into it.

Hairstyles get none: MakeHuman ties them to the head, which no body
slider moves.
"""

import argparse
import glob
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np  # noqa: E402

from glb import Glb  # noqa: E402

PARTS_FILE = "HumanParts.glb"
BODY_MESH = "Body"
# The shapes carried: the body's sliders (`body.py`), the bust's size and
# firmness (`build.SHAPES`), which came after the wardrobe was converted,
# and the pose correctives (`correctives.py`).
CARRIED = ("Body_", "Bust_", "Corrective_")
# A shape that moves no corner this far (metres) isn't written (as `build.LEAST`).
LEAST = 0.00005
# A corner that moves less than this (metres) is left out of a shape's sparse list.
KEEP = 0.000002
# How many of the skin's nearest corners a garment corner looks among
# for the triangle under it.
NEAREST = 8

FLOAT, UINT16, UINT32 = 5126, 5123, 5125
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
NUMPY = {FLOAT: np.float32, UINT16: np.uint16, UINT32: np.uint32, 5121: np.uint8}


def read(glb, index):
    """An accessor's values as an array (count, width), sparse ones filled in."""
    accessor = glb.json["accessors"][index]
    count, width = accessor["count"], WIDTH[accessor["type"]]
    kind = NUMPY[accessor["componentType"]]
    out = np.zeros((count, width), dtype=kind)
    if "bufferView" in accessor:
        view = glb.json["bufferViews"][accessor["bufferView"]]
        if view.get("byteStride", 0) not in (0, width * np.dtype(kind).itemsize):
            raise ValueError("interleaved accessors aren't read here")
        out = np.frombuffer(glb.view(accessor["bufferView"]), kind, count * width,
                            accessor.get("byteOffset", 0)).reshape(count, width).copy()
    sparse = accessor.get("sparse")
    if sparse:
        at = np.frombuffer(glb.view(sparse["indices"]["bufferView"]), NUMPY[sparse["indices"]["componentType"]],
                           sparse["count"], sparse["indices"].get("byteOffset", 0))
        values = np.frombuffer(glb.view(sparse["values"]["bufferView"]), kind, sparse["count"] * width,
                               sparse["values"].get("byteOffset", 0)).reshape(-1, width)
        out[at.astype(np.int64)] = values
    return out


def add_view(glb, data):
    """Appends bytes to the file's buffer as a new buffer view; its index."""
    glb.bin = glb.bin + b"\0" * (-len(glb.bin) % 4)
    glb.json["bufferViews"].append({"buffer": 0, "byteOffset": len(glb.bin), "byteLength": len(data)})
    glb.bin = glb.bin + data
    return len(glb.json["bufferViews"]) - 1


def add_sparse(glb, moves, keep):
    """A sparse VEC3 float accessor of `moves` at the corners `keep`."""
    at = np.nonzero(keep)[0]
    if not len(at):  # A sparse accessor lists at least one corner.
        at = np.array([0])
    small = len(moves) <= 65535
    indices = add_view(glb, at.astype(np.uint16 if small else np.uint32).tobytes())
    values = add_view(glb, moves[at].astype(np.float32).tobytes())
    full = np.zeros_like(moves, dtype=np.float32)
    full[at] = moves[at]
    glb.json["accessors"].append({
        "componentType": FLOAT, "count": int(len(moves)), "type": "VEC3",
        "min": [float(v) for v in full.min(axis=0)], "max": [float(v) for v in full.max(axis=0)],
        "sparse": {"count": int(len(at)),
                   "indices": {"bufferView": indices, "componentType": UINT16 if small else UINT32},
                   "values": {"bufferView": values}}})
    return len(glb.json["accessors"]) - 1


class Skin:
    """The body's skin at rest and its slider shapes, from the built parts file."""

    def __init__(self, path, prefixes=CARRIED):
        self.prefixes = prefixes
        glb = Glb(path)
        mesh = next(m for m in glb.json["meshes"] if m.get("name") == BODY_MESH)
        primitive = mesh["primitives"][0]
        self.points = read(glb, primitive["attributes"]["POSITION"]).astype(np.float64)
        self.faces = read(glb, primitive["indices"]).reshape(-1, 3).astype(np.int64)
        names = mesh["extras"]["targetNames"]
        self.shapes = {}
        for name, target in zip(names, primitive["targets"]):
            if name.startswith(prefixes):
                self.shapes[name] = (read(glb, target["POSITION"]).astype(np.float64),
                                     read(glb, target["NORMAL"]).astype(np.float64) if "NORMAL" in target else None)
        self.touching = [[] for _ in range(len(self.points))]
        for index, corners in enumerate(self.faces):
            for corner in corners:
                self.touching[corner].append(index)

    def nearest_corners(self, points, count):
        out = np.zeros((len(points), count), dtype=np.int64)
        for start in range(0, len(points), 256):
            d = ((points[start:start + 256, None, :] - self.points[None]) ** 2).sum(axis=-1)
            out[start:start + 256] = np.argpartition(d, count, axis=1)[:, :count]
        return out

    def bind(self, points):
        """Each point's triangle of the skin (its three corners) and its
        place in it (three weights), at the skin's nearest point."""
        near = self.nearest_corners(points, NEAREST)
        candidates = [sorted({t for c in row for t in self.touching[c]}) for row in near]
        best = np.full(len(points), np.inf)
        corners = np.zeros((len(points), 3), dtype=np.int64)
        weights = np.zeros((len(points), 3))
        for k in range(max(len(c) for c in candidates)):
            triangle = self.faces[[c[k] if k < len(c) else c[0] for c in candidates]]
            w, at = closest_on_triangles(points, *(self.points[triangle[:, i]] for i in range(3)))
            d = np.linalg.norm(points - at, axis=1)
            better = d < best
            best[better], corners[better], weights[better] = d[better], triangle[better], w[better]
        return corners, weights


def closest_on_triangles(p, a, b, c):
    """The nearest point of each triangle (a, b, c) to each p: its weights
    on the three corners, and the point (Ericson, Real-Time Collision
    Detection, 5.1.5)."""
    ab, ac, ap = b - a, c - a, p - a
    d1, d2 = (ab * ap).sum(-1), (ac * ap).sum(-1)
    bp = p - b
    d3, d4 = (ab * bp).sum(-1), (ac * bp).sum(-1)
    cp = p - c
    d5, d6 = (ab * cp).sum(-1), (ac * cp).sum(-1)
    va, vb, vc = d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2

    def ratio(top, bottom):
        return top / np.where(bottom == 0, 1.0, bottom)

    total = va + vb + vc
    v, w = ratio(vb, total), ratio(vc, total)
    out = np.stack([1 - v - w, v, w], axis=-1)
    done = np.zeros(len(p), dtype=bool)

    def put(where, weights):
        nonlocal done
        where = where & ~done
        out[where] = weights[where] if weights.ndim == 2 else weights
        done = done | where

    zero = np.zeros(len(p))
    put((d1 <= 0) & (d2 <= 0), np.array([1.0, 0.0, 0.0]))
    put((d3 >= 0) & (d4 <= d3), np.array([0.0, 1.0, 0.0]))
    put((d6 >= 0) & (d5 <= d6), np.array([0.0, 0.0, 1.0]))
    t = ratio(d1, d1 - d3)
    put((vc <= 0) & (d1 >= 0) & (d3 <= 0), np.stack([1 - t, t, zero], -1))
    t = ratio(d2, d2 - d6)
    put((vb <= 0) & (d2 >= 0) & (d6 <= 0), np.stack([1 - t, zero, t], -1))
    t = ratio(d4 - d3, (d4 - d3) + (d5 - d6))
    put((va <= 0) & (d4 - d3 >= 0) & (d5 - d6 >= 0), np.stack([zero, 1 - t, t], -1))
    return out, out[:, :1] * a + out[:, 1:2] * b + out[:, 2:3] * c


def carry(skin, path):
    """Gives the garment file at `path` the skin's slider shapes; the names
    of the shapes it follows now (all of them, its own kept ones too)."""
    glb = Glb(path)
    follows = set()
    for mesh in glb.json["meshes"]:
        names = (mesh.get("extras") or {}).get("targetNames") or []
        if len(mesh["primitives"]) > 1:
            raise ValueError(f"{path}: a mesh of more than one part isn't carried here")
        # A garment's own corrective shapes (`back_bent.py`) aren't the
        # body's: they are kept, and it follows them from no one.
        # Nor is the shape a tucked-in top wears (`tucked_in.py`).
        own = set((mesh.get("extras") or {}).get("axcenity_own_correctives") or {}) | {"Tucked_In"}
        kept = [k for k, name in enumerate(names) if not name.startswith(skin.prefixes) or name in own]
        added = []
        for primitive in mesh["primitives"]:
            targets = primitive.get("targets") or []
            targets = [targets[k] for k in kept]
            with_normals = bool(targets) and all("NORMAL" in t for t in targets)
            points = read(glb, primitive["attributes"]["POSITION"]).astype(np.float64)
            corners, weights = skin.bind(points)
            for name, (moves, turns) in skin.shapes.items():
                moved = (moves[corners] * weights[:, :, None]).sum(axis=1)
                length = np.linalg.norm(moved, axis=1)
                if length.max() <= LEAST:
                    continue
                target = {"POSITION": add_sparse(glb, moved, length > KEEP)}
                if with_normals:
                    turned = (turns[corners] * weights[:, :, None]).sum(axis=1)
                    target["NORMAL"] = add_sparse(glb, turned, length > KEEP)
                targets.append(target)
                added.append(name)
            primitive["targets"] = targets
        names = [names[k] for k in kept] + added
        mesh.setdefault("extras", {})["targetNames"] = names
        mesh["weights"] = [0.0] * len(names)
        follows.update(name for name in names if name not in own)
    glb.write(path)
    return follows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder (its parts file and wardrobe)")
    args = parser.parse_args()
    skin = Skin(os.path.join(args.folder, PARTS_FILE))
    print(f"wardrobe shapes: {len(skin.shapes)} body shapes")
    for manifest in sorted(glob.glob(os.path.join(args.folder, "wardrobe", "*", "*.item.json"))):
        with open(manifest, encoding="utf-8") as f:
            item = json.load(f)
        model = os.path.join(os.path.dirname(manifest), item["model"]["file"])
        follows = carry(skin, model)
        fit = item.get("fit") or {}
        if fit.get("method") == "shapes":
            fit["follows"] = sorted(follows)
        with open(manifest, "w", encoding="utf-8", newline="\n") as f:
            json.dump(item, f, indent=2)
            f.write("\n")
        print(f"  {item['id']}: {sum(n.startswith(CARRIED) for n in follows)} body shapes")


if __name__ == "__main__":
    main()
