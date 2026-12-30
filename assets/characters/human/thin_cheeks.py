"""Thin bodies' cheeks: a softer hollow, and the mouth's lining under it.

The Body's mouth has an inside of its own (the lining, the piece of skin
behind the lips that `mouth_inside.py` darkens). MakeHuman's body shapes
move the face's skin, but on thin bodies they move the lining much less:
with muscle and fat both at their lowest the feminine cheek beside the
mouth comes in about 10 mm and the lining under it hardly moves, so two
of its corners, 35 mm out from the middle, came through the cheek as two
dark dots by the mouth's corners (the engine's picture of the slight
feminine body, 2026-12-30).

Two changes, in this order:

**A softer hollow.** The shape MakeHuman adds when muscle and fat are both
low (`Masculine_` and `Feminine_Muscle_Down_Fat_Down`, which no other body
uses) dug the cheek under the cheekbone into a hollow with a sharp upper
edge, so under a side light the slight bodies showed a grey bruise there.
That shape's move is smoothed over the cheek (`SOFT_STEPS` steps of
moving each corner halfway to its neighbours' mean, inside a mask from the
side of the nose to before the ear and from the jaw to under the eye, in
the base's rest metres), and its normals turn as its surface does. The
hollow stays, wider and with no edge; the other bodies don't change.

**The lining with the cheek.** For each body shape (the shapes `Human.base.json` drives from frame,
muscle, fat and age) each lining corner now moves toward or away from
the skin over it as that skin does: its move along the skin's normal is
the skin's (the nearest outer corners facing away from it, weighted by
distance), and its move along the skin keeps its own. The shapes add, so
the lining keeps its rest depth under the cheek on every mix of them.
Near the lips' inner edge, where the lining meets the lips, it fades to
its own move (none within `RIM_FROM`, all from `RIM_TO` along the lining),
and so it does near the teeth (none within `TEETH_FROM`, all from
`TEETH_TO`), so it neither tears from the lips nor goes into a tooth.

    python thin_cheeks.py
    python thin_cheeks.py --check

Run it after the shape steps and `mouth_inside.py` (after `lips_back.py`,
which moves only the rest corners, and before `default_model.py`).
It rewrites the shapes in `HumanParts.glb` and marks it
(`extras.axcenity_thin_cheeks` on the armature), so a second run changes
nothing.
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

PARTS = "HumanParts.glb"
BASE = "Human.base.json"
MARK, VERSION = "axcenity_thin_cheeks", 1
#: The shapes whose hollow is softened, and how much.
SOFTENED = ("Masculine_Muscle_Down_Fat_Down", "Feminine_Muscle_Down_Fat_Down")
SOFT_STEPS = 30
#: Where (rest metres): from the middle (none within `SOFT_IN[0]`, all
#: from `SOFT_IN[1]`) out to before the ear (all to `SOFT_OUT[0]`, none
#: past `SOFT_OUT[1]`), from the jaw (`SOFT_LOW`) to under the eye
#: (`SOFT_HIGH`), and in front (`SOFT_FRONT`).
SOFT_IN, SOFT_OUT = (0.020, 0.035), (0.065, 0.080)
SOFT_LOW, SOFT_HIGH = (1.52, 1.54), (1.61, 1.63)
SOFT_FRONT = (0.03, 0.06)
#: Along the lining from the lips' inner edge (metres): where it starts to
#: follow the skin, and where it follows it fully.
RIM_FROM, RIM_TO = 0.002, 0.006
#: The same from the teeth (straight-line metres).
TEETH_FROM, TEETH_TO = 0.0015, 0.003
#: How many skin corners each lining corner follows, and how far it looks.
NEAREST, REACH = 6, 0.03
#: How deep under the skin the lining follows it: fully within
#: `DEEP_FULL`, not past `DEEP_NONE` (the cheek beside the mouth is about
#: 10 mm thick; deeper, toward the throat, the lining lies under the jaw
#: and neck, which the body shapes move far more).
DEEP_FULL, DEEP_NONE = 0.012, 0.018


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def mesh(model, name):
    return next(m for m in model.json["meshes"] if m.get("name") == name)


def lining(points, triangles, teeth):
    """Which corners are the mouth's lining (the piece holding the skin
    deepest behind the teeth, near the middle, as `mouth_inside.py` finds
    it), and each one's distance along it from the lips' inner edge."""
    import scipy.sparse as sparse
    from scipy.sparse import csgraph
    from scipy.spatial import cKDTree

    count = len(points)
    edges = np.sort(np.concatenate([triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]]]), 1)
    graph = sparse.coo_matrix((np.ones(len(edges)), (edges[:, 0], edges[:, 1])), shape=(count, count))
    _, piece = csgraph.connected_components(graph, directed=False)
    low, high = teeth.min(axis=0), teeth.max(axis=0)
    deep = ((np.abs(points[:, 0]) < 0.01) & (points[:, 2] < low[2] + 0.01)
            & (points[:, 1] > low[1]) & (points[:, 1] < high[1]))
    if not deep.any():
        raise SystemExit("no skin behind the teeth: is this the human base?")
    inside = piece == np.bincount(piece[deep]).argmax()
    faces = triangles[inside[triangles].all(1)]
    sides = np.unique(np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1), axis=0)
    away, _ = cKDTree(points[~inside]).query(points[inside])
    rim = np.nonzero(inside)[0][away < 1e-4]
    lengths = np.linalg.norm(points[sides[:, 0]] - points[sides[:, 1]], axis=1)
    weights = sparse.coo_matrix((lengths, (sides[:, 0], sides[:, 1])), shape=(count, count))
    along = csgraph.dijkstra(weights, directed=False, indices=rim, min_only=True)
    return inside, along


def followers(points, normals, inside):
    """For each lining corner, the outer corners it follows and their
    weights (rows of `NEAREST`, the far ones weighted 0), and the skin's
    normal over it."""
    from scipy.spatial import cKDTree

    outer = np.nonzero(~inside)[0]
    tree = cKDTree(points[outer])
    corners = np.nonzero(inside)[0]
    distance, found = tree.query(points[corners], k=NEAREST * 4, distance_upper_bound=REACH)
    rows = np.zeros((len(corners), NEAREST), np.int64)
    weights = np.zeros((len(corners), NEAREST))
    over = np.zeros((len(corners), 3))
    depth = np.full(len(corners), np.inf)
    for i, k in enumerate(corners):
        good = np.isfinite(distance[i])
        candidates = outer[found[i][good]]
        # The skin over it faces away from it.
        facing = np.einsum("ij,ij->i", points[candidates] - points[k], normals[candidates]) > 0
        candidates, near = candidates[facing][:NEAREST], distance[i][good][facing][:NEAREST]
        if not len(candidates):
            continue
        depth[i] = near[0]
        rows[i, :len(candidates)] = candidates
        weights[i, :len(candidates)] = 1.0 / np.maximum(near, 1e-4)
        weights[i] /= weights[i].sum()
        normal = (normals[candidates] * weights[i, :len(candidates), None]).sum(axis=0)
        over[i] = normal / max(np.linalg.norm(normal), 1e-12)
    return corners, rows, weights, over, depth


def softened(model, writer, points, triangles, targets):
    """Smooths the `SOFTENED` shapes over the cheek; each one's largest
    change (mm)."""
    import scipy.sparse as sparse
    from scipy.spatial import cKDTree

    count = len(points)
    across = np.abs(points[:, 0])
    mask = (smooth(*SOFT_IN, across) * (1.0 - smooth(*SOFT_OUT, across))
            * smooth(*SOFT_LOW, points[:, 1]) * (1.0 - smooth(*SOFT_HIGH, points[:, 1]))
            * smooth(*SOFT_FRONT, points[:, 2]))
    # The texture's seams split corners: each split pair counts as joined.
    pairs = cKDTree(points).query_pairs(1e-6, output_type="ndarray").reshape(-1, 2)
    edges = np.concatenate([triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]], pairs])
    graph = sparse.coo_matrix((np.ones(len(edges)), (edges[:, 0], edges[:, 1])), shape=(count, count))
    graph = ((graph + graph.T) > 0).astype(np.float64).tocsr()
    degree = np.maximum(np.asarray(graph.sum(axis=1)).ravel(), 1.0)
    report = {}
    for name in SOFTENED:
        if name not in targets:
            continue
        old = read(model, targets[name]["POSITION"]).astype(np.float64)
        moves = old.copy()
        for _ in range(SOFT_STEPS):
            moves += 0.5 * mask[:, None] * ((graph @ moves) / degree[:, None] - moves)
        targets[name]["POSITION"] = writer.delta(moves, bounds=True)
        if "NORMAL" in targets[name]:
            turns = read(model, targets[name]["NORMAL"]).astype(np.float64)
            turns += normals_of(points + moves, triangles, count) - normals_of(points + old, triangles, count)
            targets[name]["NORMAL"] = writer.delta(turns, bounds=True)
        report[name] = round(float(np.linalg.norm(moves - old, axis=1).max()) * 1000, 2)
    return report


def shape_names(base):
    return [corner["shape"] for corner in base["corners"]]


def change(path, check=False):
    """Rewrites the body shapes; a report, or None when already done."""
    from scipy.spatial import cKDTree

    model = Glb(path)
    if (armature(model).get("extras") or {}).get(MARK, 0) >= VERSION:
        return None
    if check:
        return {}
    with open(os.path.join(HERE, BASE)) as file:
        names = shape_names(json.load(file))
    body = mesh(model, BODY)
    primitive = body["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    normals = normals_of(points, triangles, len(points))
    teeth = read(model, mesh(model, "Teeth")["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    inside, along = lining(points, triangles, teeth)
    corners, rows, weights, over, depth = followers(points, normals, inside)
    near_teeth, _ = cKDTree(teeth).query(points[corners])
    share = (smooth(RIM_FROM, RIM_TO, along[corners]) * smooth(TEETH_FROM, TEETH_TO, near_teeth)
             * (1.0 - smooth(DEEP_FULL, DEEP_NONE, depth)))
    targets = dict(zip((body.get("extras") or {}).get("targetNames") or [], primitive["targets"]))
    writer = Writer(model)
    report = {"softened": softened(model, writer, points, triangles, targets)}
    # The lining follows the softened shapes: their new moves first.
    writer.done()
    writer = Writer(model)
    report.update({"lining corners": int(len(corners)), "following": int((share > 0.5).sum()), "shapes": {}})
    for name in names:
        if name not in targets:
            continue
        moves = read(model, targets[name]["POSITION"]).astype(np.float64)
        skin = (moves[rows] * weights[..., None]).sum(axis=1)
        # Along the skin's normal: the skin's move in place of its own.
        gap = np.einsum("ij,ij->i", skin - moves[corners], over) * share
        if np.abs(gap).max() < 1e-5:
            continue
        moves[corners] += gap[:, None] * over
        targets[name]["POSITION"] = writer.delta(moves, bounds=True)
        report["shapes"][name] = round(float(np.abs(gap).max()) * 1000, 2)
    writer.done()
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report["bytes"] = model.write(path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    report = change(os.path.join(args.folder, PARTS), check=args.check)
    if report is None:
        print(f"thin_cheeks: {PARTS}'s thin cheeks are already done")
        return
    if args.check:
        print(f"thin_cheeks: {PARTS}'s thin cheeks are still to do")
        sys.exit(1)
    print("thin_cheeks:", json.dumps(report))


if __name__ == "__main__":
    main()
