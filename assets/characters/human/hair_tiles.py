"""Gives a tiled hairstyle's loose tiles the head's smooth normals.

MakeHuman's afro is a cap with 338 small square tiles of curls over it.
Each tile is its own flat quad, about 44 mm across, tilted 20 to 30
degrees off the scalp, and each shows the whole curl strip of the atlas.
Lit by its own flat normal, every tile took a different share of the
light from its neighbour, so in the face view the afro was crossed by a
regular grid of dark seams a tile apart (PC pictures, 2026-12-24: rows
46 to 50 px and columns 57 px apart over the forehead, 3 to 5 levels
darker). The Hair model lights a shell by its normal (`hair_shell`), and
its strands (`.groom`) are lifted along it, so a tile's corners now take
the normal of the cap under them instead: the light runs across the
tiles as it does across the head.

Run it on the hairstyles in `STYLES`, after `hair.py` and
`hair_detail.py`. It marks each (`extras.axcenity_hair_tiles` on the
material), so a second run changes nothing. Plain NumPy, no Blender::

    python hair_tiles.py [--folder hair] [--only afro01]
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import Writer, read  # noqa: E402

FOLDER = "hair"
MARK, VERSION = "axcenity_hair_tiles", 1
#: The hairstyles made of loose tiles over a cap.
STYLES = ("afro01", "afro01_short_curls")
#: A tile is a piece of the mesh with no more corners than this (a quad
#: is 4); anything larger is the cap.
TILE_CORNERS = 8
#: How many of the cap's nearest corners a tile corner's normal is
#: blended from (by inverse distance), so it doesn't step from one cap
#: corner to the next.
NEAREST = 6


def pieces(triangles, count):
    """The connected piece of the mesh each corner is in, and each piece's
    size in corners."""
    parent = np.arange(count)

    def root(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for a, b, c in triangles:
        for u, v in ((a, b), (b, c)):
            ru, rv = root(u), root(v)
            if ru != rv:
                parent[ru] = rv
    piece = np.array([root(x) for x in range(count)])
    _, inverse, sizes = np.unique(piece, return_inverse=True, return_counts=True)
    return inverse, sizes[inverse]


def smooth_normals(points, normals, triangles):
    """`normals` with each loose tile's corners given the cap's normal
    under them. Returns (normals, how many corners changed)."""
    used = np.zeros(len(points), bool)
    used[triangles.reshape(-1)] = True
    _, size = pieces(triangles, len(points))
    tile = used & (size <= TILE_CORNERS)
    cap = used & ~tile
    if not tile.any() or not cap.any():
        return normals, 0
    cap_points, cap_normals = points[cap], normals[cap]
    out = normals.copy()
    for i in np.nonzero(tile)[0]:
        d = np.linalg.norm(cap_points - points[i], axis=1)
        near = np.argpartition(d, NEAREST)[:NEAREST]
        w = 1.0 / np.maximum(d[near], 1e-4)
        n = (cap_normals[near] * w[:, None]).sum(axis=0)
        n /= max(np.linalg.norm(n), 1e-9)
        # Keep the tile's own side: its normal pointed out from the head.
        if np.dot(n, normals[i]) < 0.0:
            n = -n
        out[i] = n
    return out, int(tile.sum())


def rebuild(path):
    model = Glb(path)
    material = model.json["materials"][0]
    extras = material.setdefault("extras", {})
    if extras.get(MARK, 0) >= VERSION:
        return None
    primitive = model.json["meshes"][0]["primitives"][0]
    attributes = primitive["attributes"]
    points = read(model, attributes["POSITION"]).astype(np.float64)
    normals = read(model, attributes["NORMAL"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    smoothed, changed = smooth_normals(points, normals, triangles)
    write = Writer(model)
    attributes["NORMAL"] = write.dense(smoothed, np.float32)
    write.done()
    extras[MARK] = VERSION
    return {"tile corners": changed, "bytes": model.write(path)}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=os.path.join(HERE, FOLDER))
    parser.add_argument("--only", action="append", help="only hairstyles whose folder has this in its name")
    args = parser.parse_args()
    for name in STYLES:
        folder = os.path.join(args.folder, name)
        if not os.path.isdir(folder) or (args.only and not any(o in name for o in args.only)):
            continue
        for file in sorted(os.listdir(folder)):
            if file.endswith(".glb"):
                report = rebuild(os.path.join(folder, file))
                print(f"hair_tiles: {name}/{file}: {report or 'already done'}")


if __name__ == "__main__":
    main()
