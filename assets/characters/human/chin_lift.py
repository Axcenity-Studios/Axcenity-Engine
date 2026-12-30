"""The chin pushed up with the lower lip (`Chin_Raise`).

MakeHuman's unit behind `Chin_Raise` (`mouth-eversion`) only pushes the
lower lip up and out: the skin below it moves up to 3.6 mm and the chin
itself stays where it was. In a face that cries, pouts or doubts, the
muscle of the chin (mentalis) pushes the whole chin up into the lip, so
the chin bunches, the fold under the lip fills in and the lower lip is
pushed up from below (the reference photos' Grief, Pouting and Sad; the
coordinator, 2026-12-30: "The chin matters as much as the mouth in the
photo").

This step adds that to `Chin_Raise`: the chin's front (from `LOW`, above
its underside, to `HIGH`, through the lower half of the lower lip;
`ACROSS` either side of the middle, in front of `FRONT`; in the base's
rest metres) moves up `LIFT` and forward `AHEAD`, eased over the mesh
(`STEPS`) so its edges make no step, and its normals turn as its surface
does: about 6.6 mm at most, so the lower lip is pushed up from below and
its lower edge flattens, as the photo's does. The mouth's lining is left
alone. Starting under the chin, it opened a pale line along the jaw's
underside; Laughing (`Chin_Raise` 0.5) looks the same with it.

    python chin_lift.py
    python chin_lift.py --check

Run it after `smile_cheeks.py` and before `default_model.py`. It rewrites
the shape in `HumanParts.glb` and marks it (`extras.axcenity_chin_lift`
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
MARK, VERSION = "axcenity_chin_lift", 1
SHAPE = "Chin_Raise"
LIFT, AHEAD = 0.008, 0.004
# Up the face: none below LOW[0] (under the chin), all from LOW[1] to
# HIGH[0], none from HIGH[1] (the lower lip, which the unit already moves).
LOW, HIGH = (1.522, 1.534), (1.552, 1.566)
ACROSS = (0.010, 0.024)
FRONT = (0.100, 0.125)
STEPS = 10


def change(path, check=False, lift=LIFT, ahead=AHEAD):
    """Adds the chin's lift to `Chin_Raise`; a report, or None when done."""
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
    share = (smooth(*LOW, points[:, 1]) * (1.0 - smooth(*HIGH, points[:, 1])) * (1.0 - smooth(*ACROSS, np.abs(points[:, 0])))
             * smooth(*FRONT, points[:, 2]) * ~inside)
    pairs = cKDTree(points).query_pairs(1e-6, output_type="ndarray").reshape(-1, 2)
    edges = np.concatenate([triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]], pairs])
    graph = sparse.coo_matrix((np.ones(len(edges)), (edges[:, 0], edges[:, 1])), shape=(count, count))
    graph = ((graph + graph.T) > 0).astype(np.float64).tocsr()
    degree = np.maximum(np.asarray(graph.sum(axis=1)).ravel(), 1.0)
    # The share eased over the mesh, so its edge doesn't make a step.
    soft = share.copy()
    held = ~inside
    for _ in range(STEPS):
        soft = np.where(held, 0.5 * soft + 0.5 * (graph @ soft) / degree, soft)
    soft = np.where(inside, 0.0, soft)
    targets = dict(zip(body.get("extras", {}).get("targetNames") or [], primitive["targets"]))
    old = read(model, targets[SHAPE]["POSITION"]).astype(np.float64)
    moves = old.copy()
    moves[:, 1] += soft * lift
    moves[:, 2] += soft * ahead
    writer = Writer(model)
    targets[SHAPE]["POSITION"] = writer.delta(moves, bounds=True)
    if "NORMAL" in targets[SHAPE]:
        turns = read(model, targets[SHAPE]["NORMAL"]).astype(np.float64)
        turns += normals_of(points + moves, triangles, count) - normals_of(points + old, triangles, count)
        targets[SHAPE]["NORMAL"] = writer.delta(turns, bounds=True)
    writer.done()
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report = {"corners": int((soft > 0.01).sum()), "lift_mm": round(float(soft.max() * lift * 1000), 2)}
    report["bytes"] = model.write(path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the chin's lift isn't in the shape yet")
    args = parser.parse_args()
    report = change(os.path.join(args.folder, PARTS), check=args.check)
    if args.check:
        raise SystemExit(0 if report is None else 1)
    print(json.dumps(report) if report is not None else f"{PARTS}: already done")


if __name__ == "__main__":
    main()
