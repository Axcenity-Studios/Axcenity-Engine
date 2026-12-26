"""Lays the smiling upper lip on the upper teeth.

MakeHuman's upper lip sits about 2.5 mm in front of the teeth and gum at
rest, with air between them (closed, nothing shows it). Raised in a smile,
its lower face stood out flat from the teeth with that gap under it, so a
side view of an open smile showed a shelf of lip in front of the teeth
(the coordinator beside Paul's photographs, late on 2026-12-25: "the upper
lip still sticks out flat with a gap down to the teeth"; rolling the lip
in instead showed bright slivers). This adds to `Upper_Lip_Raise` (and its
left and right halves) the move that, in the open smiles (`REFERENCES`,
the faces' own presets), brings the lip's inside back to `GAP` in front of
the teeth's front, its front `OUTER` as far, and the skin above it less
toward the nose (`HOLD`, `RISE`). Nowhere does it go nearer the teeth
than half of `GAP`. Each smile raises the lip by its own
share, so the move is the one each needs divided by its share, averaged.
It fades out toward the mouth's corners, where the teeth turn back
(`SIDE_FROM`, `SIDE_TO`).

    python lip_fit.py            (no Blender needed)
    python lip_fit.py --check

Run it after `awake.py` (whose rest mouth it fits) and before
`default_model.py`. It rewrites `HumanParts.glb` in place and marks the
armature (`extras.axcenity_lip_fit`); it refuses a file it has changed.
"""

import argparse
import json
import os
import sys

import numpy as np
from scipy.ndimage import maximum_filter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from correctives import smooth  # noqa: E402
from face_shapes import DATA, Body, relaxed  # noqa: E402
from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402
from teeth import jaw_share  # noqa: E402

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_lip_fit", 1
#: The faces whose upper lip is fitted, from the engine's presets.
REFERENCES = ("Happy", "Excited", "Laughing")
PRESETS = os.path.join(HERE, "..", "..", "..", "crates", "anim", "faces", "expressions")
#: The shape that raises the upper lip, which carries the fit.
RAISE = "Upper_Lip_Raise"
#: How far in front of the teeth's front the lip's inside lies (metres).
GAP = 0.0008
#: The share of the inside's move that the lip's front takes (the lip in
#: between less the farther in front of its inside, over `OUTER_OVER`):
#: the smiles' lip was already stretched to 3 mm thick, so it keeps a
#: little more than that.
OUTER, OUTER_OVER = 0.7, 0.002
#: How far above the gum's top the move fades out (the skin up to the nose).
FADE_ABOVE = 0.006
#: How far above the lip's lowest point the move is whole (its red), and
#: over how far above that it fades out (the skin up to the nose).
HOLD, RISE = 0.002, 0.006
#: From how far out from the middle the move fades, to none at the second.
SIDE_FROM, SIDE_TO = 0.012, 0.022
#: The teeth's front is read on a grid of this step (metres).
STEP = 0.0005
#: Rounds of averaging the move, so it has no edge.
RELAX = 3


def posed(model, mesh, controls):
    """The mesh's corners with the face `controls` on."""
    primitive = mesh["primitives"][0]
    names = (mesh.get("extras") or {}).get("targetNames") or []
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    for name, weight in controls.items():
        if name in names and weight:
            points = points + min(max(weight, 0.0), 1.0) * read(
                model, primitive["targets"][names.index(name)]["POSITION"]).astype(np.float64)
    return points


def teeth_front(upper):
    """The upper teeth's and gum's front (largest z) on a grid of x and y:
    a function of points' x and y, and the grid's lowest and highest y."""
    x0, y0 = upper[:, 0].min(), upper[:, 1].min()
    ix = np.round((upper[:, 0] - x0) / STEP).astype(int)
    iy = np.round((upper[:, 1] - y0) / STEP).astype(int)
    grid = np.full((ix.max() + 1, iy.max() + 1), -np.inf)
    np.maximum.at(grid, (ix, iy), upper[:, 2])
    # Cells no corner fell in take their neighbours' front.
    for _ in range(6):
        empty = ~np.isfinite(grid)
        if not empty.any():
            break
        padded = np.pad(grid, 1, constant_values=-np.inf)
        around = np.max([padded[1 + a:padded.shape[0] - 1 + a, 1 + b:padded.shape[1] - 1 + b]
                         for a in (-1, 0, 1) for b in (-1, 0, 1)], axis=0)
        grid[empty] = around[empty]
    # Each cell the front within a step of it: a cell can hold only a
    # tooth's back, where the corners are sparser than the grid.
    grid = maximum_filter(grid, size=3, mode="nearest")
    top = upper[:, 1].max()

    def front(points):
        i = np.clip(np.round((points[:, 0] - x0) / STEP).astype(int), 0, grid.shape[0] - 1)
        j = np.clip(np.round((np.minimum(points[:, 1], top) - y0) / STEP).astype(int), 0, grid.shape[1] - 1)
        return grid[i, j]

    return front, y0, top


def fitted_move(body, model, teeth_mesh, upper_share, controls):
    """The move that lays the upper lip on the teeth in the face
    `controls` (metres, per body corner)."""
    skin = posed(model, body.mesh, controls)
    teeth = posed(model, teeth_mesh, controls)[upper_share > 0.5]
    front, low, top = teeth_front(teeth)
    depth = skin[:, 2] - front(skin)
    out = np.abs(skin[:, 0])
    region = ((1.0 - body.jaw) ** 2 * (1.0 - smooth((out - SIDE_FROM) / (SIDE_TO - SIDE_FROM)))
              * smooth((skin[:, 1] - (low - 0.001)) / 0.001)
              * (1.0 - smooth((skin[:, 1] - top) / FADE_ABOVE)))
    region[~np.isfinite(depth) | (depth < -0.0005) | (depth > 0.015)] = 0.0
    depth = np.where(region > 0.0, depth, np.nan)
    # The lip's inside: its least depth in front of the teeth, column by
    # column across the mouth (1 mm wide), over the teeth and the gum.
    inside = (region > 0.5) & (skin[:, 1] < top)
    columns = np.round(skin[:, 0] / 0.001).astype(int)
    span = np.arange(-int(SIDE_TO / 0.001) - 1, int(SIDE_TO / 0.001) + 2)
    least = np.full(len(span), np.nan)
    for k, c in enumerate(span):
        here = inside & (columns == c)
        if here.any():
            least[k] = depth[here].min()
    known = np.isfinite(least)
    least = np.interp(span, span[known], least[known])
    # Smoothed across (a 2 mm Gaussian), so neighbouring columns agree.
    kernel = np.exp(-(np.arange(-4, 5) / 2.0) ** 2)
    least = np.convolve(np.pad(least, 4, mode="edge"), kernel / kernel.sum(), mode="valid")
    # And the lip's lowest point in each column, above which the move is
    # whole for `HOLD` and fades out over `RISE` toward the nose.
    lowest = np.full(len(span), np.nan)
    for k, c in enumerate(span):
        here = (region > 0.5) & (columns == c)
        if here.any():
            lowest[k] = skin[here, 1].min()
    known = np.isfinite(lowest)
    lowest = np.interp(span, span[known], lowest[known])
    lowest = np.convolve(np.pad(lowest, 4, mode="edge"), kernel / kernel.sum(), mode="valid")
    at = np.clip(columns - span[0], 0, len(span) - 1)
    gap = least[at]
    rise = skin[:, 1] - lowest[at]
    held = 1.0 - smooth((rise - HOLD) / RISE)
    # The inside all the way, the lip in front of it `OUTER` of that.
    over = np.nan_to_num(depth - gap)
    back = np.maximum(gap - GAP, 0.0) * (OUTER + (1.0 - OUTER) * np.exp(-np.maximum(over, 0.0) / OUTER_OVER))
    move = np.zeros_like(skin)
    move[:, 2] = -back * region * held
    return move, depth


def fit(model, report):
    with open(os.path.join(HERE, DATA), encoding="utf-8") as f:
        data = json.load(f)
    body = Body(model, data)
    teeth_mesh = next(m for m in model.json["meshes"] if m.get("name") == "Teeth")
    upper_share = 1.0 - jaw_share(model, "Teeth")
    shares = []
    for name in REFERENCES:
        with open(os.path.join(PRESETS, f"{name}.expression.json"), encoding="utf-8") as f:
            controls = json.load(f)["controls"]
        raised = float(controls.get(RAISE, 0.0))
        if raised <= 0.0:
            continue
        move, depth = fitted_move(body, model, teeth_mesh, upper_share, controls)
        shares.append((move / raised, depth, raised))
        report[name] = round(float(-move[:, 2].min() * 1000), 2)
    unit = relaxed(body, np.mean([share for share, _, _ in shares], axis=0), RELAX)
    # Averaged, a corner can be moved past what a face leaves room for.
    for _, depth, raised in shares:
        room = np.where(np.isfinite(depth), np.maximum(depth - 0.5 * GAP, 0.0) / raised, np.inf)
        unit[:, 2] = np.maximum(unit[:, 2], -room)
    # The left half for `_Left` (+x), the right for `_Right`, half each at
    # the middle, as `face_shapes` splits the smile's lips.
    left = smooth(0.5 + body.rest[:, 0] / 0.012)
    parts = {RAISE: unit, f"{RAISE}_Left": unit * left[:, None], f"{RAISE}_Right": unit * (1.0 - left[:, None])}
    names = body.mesh["extras"]["targetNames"]
    primitive = body.mesh["primitives"][0]
    writer = Writer(model)
    for name, added in parts.items():
        if name not in names:
            continue
        target = primitive["targets"][names.index(name)]
        moves = body.shapes[name] + added
        target["POSITION"] = writer.delta(moves, bounds=True)
        if "NORMAL" in target:
            target["NORMAL"] = writer.delta(body.turns(moves), least=1e-4)
    writer.done()
    report["most"] = round(float(np.linalg.norm(unit, axis=1).max() * 1000), 2)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the smile's lip isn't fitted yet")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has lip fit version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done:
        raise SystemExit(f"{PARTS} already has the smile's lip fitted (version {done}): build it again first")
    report = {}
    fit(model, report)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    print(f"lip fit: the smiles' upper lip moved back (mm): {report}")


if __name__ == "__main__":
    main()
