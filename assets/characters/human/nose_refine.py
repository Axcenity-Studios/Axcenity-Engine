"""Gives the sides of the nose and the cheek beside them a finer surface.

MakeHuman's triangles along the side of the nose are long and thin, 3 to
17 mm, so a light from the side drew the nose's shadow on the cheek as a
row of straight steps and spikes: in the engine's captures and in Blender
alike, where the shading's smooth normals meet the flat triangles the
shadow is cast from (the lighting work, 2026-12-26). This divides those
triangles in four, as `refine.py` divides the hands', but keeps every old
corner where it is, in the rest face and in every shape: the surface is
rounded by Loop's rules and then moved back onto the old corners
(`refine.divide_mesh`, `keep_corners`), so the new corners lie on a
rounded surface through the old ones (0.6 mm off the old triangles' edges
for most, 1.1 mm at most), every expression keeps the face it had at the
old corners, and the shadow's edge follows a rounded nose. The normals
are not worked out again over the new surface (version 1 did, and the
surface's small waves between the old corners drew a bruise-like patch
on the cheek under a side light): the old corners keep theirs, and each
new corner takes the mean of its two.

Left out (`chosen`): the skin within 3 mm of an eyeball and under the eyes
(divided there, a laugh's bunched lower lids folded the new triangles over
into dark specks), and the upper lip below the nose (Screaming's raised
lip did the same). Across the 49 expressions no new triangle turns over
that wasn't part of one that already did.

    python nose_refine.py            (no Blender needed)
    python nose_refine.py --check

Run it after `face_shapes.py`, `awake.py`, `lips.py` and
`brow_thickness.py` (it divides their shapes too, so run them first), then
`refine_covers.py` and `default_model.py`. It rewrites `HumanParts.glb`
in place and marks the armature (`extras.axcenity_nose_refine`), so a
second run changes nothing. The new corners come after the body's own, so
nothing that names a corner of the body changes meaning.
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import BODY, armature, divide_mesh, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_nose_refine", 2
#: The skin divided, in the rest body's metres (x across, y up, z forward):
#: within `ACROSS` of the face's middle, from `BELOW` up to `UNDER_EYES`
#: (up to `BRIDGE_TOP` within `BRIDGE` of the middle, the nose's bridge),
#: and in front of `BEHIND`.
ACROSS, BELOW, UNDER_EYES, BEHIND = 0.05, 1.575, 1.615, 0.11
BRIDGE, BRIDGE_TOP = 0.012, 1.645
#: The skin kept clear of the eyeballs (beyond their surface).
EYE_CLEAR = 0.003
#: The upper lip left out: within `LIP_ACROSS` of the middle, below `LIP_TOP`.
LIP_ACROSS, LIP_TOP = 0.015, 1.597


def chosen(model):
    """Each body corner that may be divided round (rest positions)."""
    def points(name):
        mesh = next(m for m in model.json["meshes"] if m.get("name") == name)
        return read(model, mesh["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)

    body, eyes = points(BODY), points("Eyes")
    x, y, z = body[:, 0], body[:, 1], body[:, 2]
    inside = ((np.abs(x) < ACROSS) & (y > BELOW) & (z > BEHIND)
              & ((y < UNDER_EYES) | ((np.abs(x) < BRIDGE) & (y < BRIDGE_TOP)))
              & ~((np.abs(x) < LIP_ACROSS) & (y < LIP_TOP)))
    for side in (1.0, -1.0):
        ball = eyes[np.sign(eyes[:, 0]) == side]
        centre = ball.mean(axis=0)
        # The ball's own radius: its median distance (the mesh also has a
        # few corners further out, in front of the iris).
        radius = np.median(np.linalg.norm(ball - centre, axis=1))
        inside &= np.linalg.norm(body - centre, axis=1) >= radius + EYE_CLEAR
    return inside


def change(path, check=False):
    model = Glb(path)
    extras = armature(model).get("extras") or {}
    if extras.get(MARK, 0) >= VERSION:
        return None
    if extras.get(MARK):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    if check:
        return {"todo": True}
    inside = chosen(model)
    report = {}
    divide_mesh(model, BODY, lambda names, top, corners: inside[corners].all(axis=1), report,
                keep_corners=True)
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
        print(f"nose_refine: {PARTS} already has its finer nose")
        return
    if args.check:
        print(f"nose_refine: {PARTS} still has MakeHuman's nose")
        sys.exit(1)
    print("nose_refine:", json.dumps(report))


if __name__ == "__main__":
    main()
