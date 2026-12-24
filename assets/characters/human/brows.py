"""Seats the brows on the skin and keeps their fine hairs.

MakeHuman's brows (`eyebrow008`) are cards cut out by their painting's
alpha, and in Paul's pictures of the smiles (2026-12-24) they read as
thin, broken and speckled, "like low-res alpha cutouts hovering slightly
off the brow ridge". Two causes, both measured on the base:

- **The cut-off.** The painting draws the brow as many fine hairs, most of
  them faint: half of its painted texels are under half opacity, and the
  glTF default cut-off (0.5) kept 5.4 % of the map, the darkest cores of
  the hairs, as broken dashes where nothing hashes the cut (no TAA). At
  `CUTOFF` it keeps 8.3 %; under TAA the Hair model hashes the cut over
  0.3 either side of it (`HAIR_HASH_BAND`), so the faint hairs from 0.05
  up draw by their opacity and the brow is soft and whole. (0.2 kept 11 %
  and drew the brow as one solid dark shape.)
- **The seat.** The cards' corners lay from 0.8 mm inside the skin to 2.5
  mm off it (median 0.6, one in ten over 1.6), so parts of the cards sank
  under the skin and others stood off the ridge. Each corner is moved
  along the skin's normal to `SEAT` off it.

This step, in plain Python with NumPy and SciPy, rewrites the `Brows`
mesh's corners and its material's cut-off in `HumanParts.glb`, in place,
and marks the file (`extras.axcenity_brows` on the armature). A second run
changes nothing. Run it before `face_shapes.py`, whose brow shapes
follow the skin round each corner as it is:

    python brows.py            (no Blender needed)
    python brows.py --check    (fails while the base still has the old brows)
"""

import argparse
import os
import struct
import sys

import numpy as np
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import armature, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK = "axcenity_brows"
VERSION = 1
#: The brows' alpha cut-off: where the painting's faint hairs still count.
CUTOFF = 0.35
#: How far off the skin each card corner sits (metres): clear of the skin
#: where the cards' brow shapes follow it less closely than the skin moves
#: (up to 0.6 mm, `face_shapes.smooth_binding`); 0.25 mm showed the skin
#: through the cards' seams in Happy and Worried.
SEAT = 0.0007
#: Points drawn on each skin triangle near the brows to find the skin under
#: a corner (the same each run).
SAMPLES = 200


def part(model, name):
    """(primitive, positions) of the mesh node named `name`."""
    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == name:
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            return primitive, read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    raise SystemExit(f"{PARTS} has no {name}")


def skin_under(body, normals, triangles, points):
    """Each point's offset along the skin's normal, and that normal: the
    nearest of points drawn over the skin's triangles round them."""
    low, high = points.min(axis=0) - 0.02, points.max(axis=0) + 0.02
    near = np.all([((body[triangles[:, k]] > low) & (body[triangles[:, k]] < high)).all(axis=1)
                   for k in range(3)], axis=0)
    tris = triangles[near]
    draw = np.random.default_rng(0).random((len(tris), SAMPLES, 2))
    over = draw.sum(axis=2) > 1
    draw[over] = 1 - draw[over]
    a, b, c = (body[tris[:, k]][:, None] for k in range(3))
    drawn = (a * (1 - draw[..., :1] - draw[..., 1:]) + b * draw[..., :1] + c * draw[..., 1:]).reshape(-1, 3)
    normal = normals[tris].sum(axis=1)
    normal /= np.linalg.norm(normal, axis=1)[:, None]
    normal = np.repeat(normal, SAMPLES, axis=0)
    _, nearest = cKDTree(drawn).query(points)
    return ((points - drawn[nearest]) * normal[nearest]).sum(axis=1), normal[nearest]


def write_positions(model, accessor_index, positions):
    """Writes `positions` over the accessor's own bytes, with its bounds."""
    accessor = model.json["accessors"][accessor_index]
    view = model.json["bufferViews"][accessor["bufferView"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    stride = view.get("byteStride", 12)
    data = bytearray(model.bin)
    for i, p in enumerate(positions.astype(np.float32)):
        struct.pack_into("<3f", data, start + i * stride, *p)
    model.bin = bytes(data)
    accessor["min"] = [float(v) for v in positions.min(axis=0)]
    accessor["max"] = [float(v) for v in positions.max(axis=0)]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail while the base still has the old brows")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has brows version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done == VERSION:
        print(f"{PARTS} already has brows version {VERSION}")
        return
    body_primitive, body = part(model, "Body")
    normals = read(model, body_primitive["attributes"]["NORMAL"]).astype(np.float64)
    triangles = read(model, body_primitive["indices"]).reshape(-1, 3)
    brows_primitive, brows = part(model, "Brows")
    off, normal = skin_under(body, normals, triangles, brows)
    seated = brows + (SEAT - off)[:, None] * normal
    write_positions(model, brows_primitive["attributes"]["POSITION"], seated)
    material = model.json["materials"][brows_primitive["material"]]
    material["alphaCutoff"] = CUTOFF
    print(f"Brows: {len(brows)} corners from {off.min() * 1000:.2f} to {off.max() * 1000:.2f} mm off the skin "
          f"(median {np.median(off) * 1000:.2f}) seated at {SEAT * 1000:.2f} mm; cut-off {CUTOFF}")
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)


if __name__ == "__main__":
    main()
