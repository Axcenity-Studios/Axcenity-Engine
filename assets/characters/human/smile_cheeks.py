"""Smiles' cheeks: the skin just outside the mouth's corners eased.

MakeHuman's smile shapes (`Mouth_Smile_*`, `Lip_Corner_Pull_*` and
`Mouth_Wide`) pull the corner of the mouth about 14 mm back and 9 mm up
and out, but leave the cheek a few millimetres beyond it nearly where it
was. The skin between folds up to 53 degrees across triangles 10 to 18 mm
long there, so in a laugh under a side light the cheek beside the corner
showed a hard dark wedge, a smear running down from the smile's fold (the
engine's pictures of Laughing, 2026-12-30).

Each of those shapes' moves is smoothed over the cheek outside the
corners (`STEPS` steps of moving each corner halfway to its neighbours'
mean, inside a mask from just outside the corner, `ACROSS_IN`, to before
the jaw's side, `ACROSS_OUT`, and from below the corner, `LOW`, to under
the cheekbone, `HIGH`, in front, `FRONT`; in the base's rest metres), and
its normals turn as its surface does. The mouth's lining is left alone.
The fold keeps its place; it eases out below the corner instead of ending
in a point. A finer mesh there would make a narrow fold, but it would
change every clothing fit and saved character (the coordinator,
2026-12-30).

    python smile_cheeks.py
    python smile_cheeks.py --check

Run it after `thin_cheeks.py` and before `default_model.py`. It rewrites
the shapes in `HumanParts.glb` and marks it (`extras.axcenity_smile_cheeks`
on the armature), so a second run changes nothing.
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import BODY, Writer, armature, normals_of, read  # noqa: E402
from thin_cheeks import lining, mesh, smooth  # noqa: E402

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_smile_cheeks", 1
#: The shapes eased, and how much.
SHAPES = ("Mouth_Smile_Left", "Mouth_Smile_Right", "Lip_Corner_Pull_Left", "Lip_Corner_Pull_Right", "Mouth_Wide")
STEPS = 30
#: Where (rest metres, the mouth's corner lies 28.6 mm out at 1.569 up):
#: from just outside the corner (none within `ACROSS_IN[0]`, all from
#: `ACROSS_IN[1]`; from 36 mm the corner's own triangles folded over in
#: Happy) to before the jaw's side (`ACROSS_OUT`), from below the corner
#: (`LOW`) to under the cheekbone (`HIGH`), and in front (`FRONT`). 60
#: steps ran the fold down to the jaw as one long crease.
ACROSS_IN, ACROSS_OUT = (0.037, 0.041), (0.060, 0.068)
LOW, HIGH = (1.540, 1.552), (1.596, 1.610)
FRONT = (0.07, 0.09)


def change(path, check=False):
    """Rewrites the smile shapes; a report, or None when already done."""
    import scipy.sparse as sparse
    from scipy.spatial import cKDTree

    model = Glb(path)
    if (armature(model).get("extras") or {}).get(MARK, 0) >= VERSION:
        return None
    if check:
        return {}
    body = mesh(model, BODY)
    primitive = body["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    teeth = read(model, mesh(model, "Teeth")["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    count = len(points)
    inside, _ = lining(points, triangles, teeth)
    across = np.abs(points[:, 0])
    mask = (smooth(*ACROSS_IN, across) * (1.0 - smooth(*ACROSS_OUT, across))
            * smooth(*LOW, points[:, 1]) * (1.0 - smooth(*HIGH, points[:, 1]))
            * smooth(*FRONT, points[:, 2]) * ~inside)
    # The texture's seams split corners: each split pair counts as joined.
    pairs = cKDTree(points).query_pairs(1e-6, output_type="ndarray").reshape(-1, 2)
    edges = np.concatenate([triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]], pairs])
    graph = sparse.coo_matrix((np.ones(len(edges)), (edges[:, 0], edges[:, 1])), shape=(count, count))
    graph = ((graph + graph.T) > 0).astype(np.float64).tocsr()
    degree = np.maximum(np.asarray(graph.sum(axis=1)).ravel(), 1.0)
    targets = dict(zip((body.get("extras") or {}).get("targetNames") or [], primitive["targets"]))
    writer = Writer(model)
    report = {}
    for name in SHAPES:
        old = read(model, targets[name]["POSITION"]).astype(np.float64)
        moves = old.copy()
        for _ in range(STEPS):
            moves += 0.5 * mask[:, None] * ((graph @ moves) / degree[:, None] - moves)
        targets[name]["POSITION"] = writer.delta(moves, bounds=True)
        if "NORMAL" in targets[name]:
            turns = read(model, targets[name]["NORMAL"]).astype(np.float64)
            turns += normals_of(points + moves, triangles, count) - normals_of(points + old, triangles, count)
            targets[name]["NORMAL"] = writer.delta(turns, bounds=True)
        report[name] = round(float(np.linalg.norm(moves - old, axis=1).max()) * 1000, 2)
    writer.done()
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report["bytes"] = model.write(path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the shapes aren't eased yet")
    args = parser.parse_args()
    report = change(os.path.join(args.folder, PARTS), check=args.check)
    if args.check:
        raise SystemExit(0 if report is None else 1)
    print(json.dumps(report) if report is not None else f"{PARTS}: already done")


if __name__ == "__main__":
    main()
