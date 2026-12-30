"""The face's handles put back on the finished body's skin.

`build.py` places the face's handles (what a person drags in Character
Studio) on MakeHuman's body as it comes out of the build
(`face.features_and_handles`). The steps after it move the rest face:
`awake.py` takes the mouth back and narrows the head, `lips_back.py` takes
the lips back toward the teeth, and the handles stayed where the old skin
was. The lower lip's anchor was left 6.6 mm in front of the skin, the upper
lip's 5.2 mm, the mouth's corner 3.3 mm and the cheekbones 2.1 mm, so
Character Studio drew them in the air (`crates/player/src/handle_tests.rs`).

Each handle keeps its place: its anchor goes to the skin's corner nearest
it on the body in `HumanParts.glb` as it is now (as the engine finds that
corner: nearest among all the body's corners, from the bone's head where
the skin was bound to it), and each slider it drives is measured again
there, by the build's rule (the move from the slider's lowest value to its
highest, and the framings it can be dragged in). Placing the handles anew
by the build's rule (the corner a shape moves most) would move some far
from where they were: the chin's went 10 mm down under it, where the
shape's moves are nearly even. It writes the handles into `Human.build.json`
(so `manifests.py` writes the same again) and `Human.base.json`. Run it after
the last step that moves the rest face or a face slider's shape
(`smile_cheeks.py`) and after any `manifests.py`; a second run changes
nothing.

    python -I assets/characters/human/face_handles.py [--check]
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import face  # noqa: E402
from glb import Glb  # noqa: E402
from refine import BODY, read  # noqa: E402

PARTS = "HumanParts.glb"
BUILD = "Human.build.json"
BASE = "Human.base.json"


def blender(rows):
    """glTF-space rows (Y up, front +Z) in Blender's (Z up, front -Y), the
    space `face.features_and_handles` works in."""
    rows = np.asarray(rows, dtype=np.float64)
    return np.stack([rows[..., 0], -rows[..., 2], rows[..., 1]], axis=-1)


def body_of(model):
    """(rest corners, {shape: every corner's move}, {bone: head}) of the
    body, all in Blender's space."""
    nodes = model.json["nodes"]
    node = next(n for n in nodes if n.get("name") == BODY and "mesh" in n)
    mesh = model.json["meshes"][node["mesh"]]
    if len(mesh["primitives"]) != 1:
        raise SystemExit(f"{BODY} has {len(mesh['primitives'])} pieces; this reads one")
    primitive = mesh["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"])
    names = mesh["extras"]["targetNames"]
    moves = {name: blender(read(model, target["POSITION"]))
             for name, target in zip(names, primitive["targets"])}
    skin = model.json["skins"][node["skin"]]
    binds = read(model, skin["inverseBindMatrices"]).reshape(-1, 4, 4)
    heads = {}
    for joint, bind in zip(skin["joints"], binds):
        # glTF stores a matrix column by column: `bind.T` is the matrix.
        heads[nodes[joint]["name"]] = blender(np.linalg.inv(bind.T.astype(np.float64))[:3, 3])
    return blender(points), moves, heads


def placed(handle, parameters, points, moves, heads):
    """`handle` with its anchor on the skin's nearest corner and its drives
    measured there."""
    head = heads[handle["anchor"]["bone"]]
    anchor = head + blender(handle["anchor"]["offset"])
    corner = int(np.linalg.norm(points - anchor, axis=1).argmin())
    drives = []
    for drive in handle["drives"]:
        p = parameters[drive["parameter"]]
        low, high = p.get("low"), p.get("high")
        # From the lowest value to the highest: a slider with a shape at
        # each end goes from one to the other.
        move = (moves[high][corner] if high else 0) - (moves[low][corner] if low else 0)
        travel = float(np.linalg.norm(move))
        drives.append({"parameter": drive["parameter"], "axis": face._gltf(move / travel),
                       "travel": round(travel, 5), "screen": {}})
    views = face._framings(drives)
    if any(not d["screen"] for d in drives):
        raise SystemExit(f"{handle['id']}: a drive no framing shows now")
    out = dict(handle)
    out["anchor"] = {"bone": handle["anchor"]["bone"], "offset": face._gltf(points[corner] - head)}
    out["drives"], out["views"] = drives, views
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--check", action="store_true", help="say whether the files are up to date")
    args = parser.parse_args()
    with open(os.path.join(HERE, BUILD), encoding="utf-8") as f:
        build = json.load(f)
    with open(os.path.join(HERE, BASE), encoding="utf-8") as f:
        base = json.load(f)
    points, moves, heads = body_of(Glb(os.path.join(HERE, PARTS)))
    parameters = {p["id"]: p for p in build["face"]["parameters"]}
    handles = [placed(h, parameters, points, moves, heads) for h in base["handles"]]
    same = build["face"]["handles"] == handles and base["handles"] == handles
    if args.check:
        print("up to date" if same else "out of date")
        sys.exit(0 if same else 1)
    old = {h["id"]: h for h in base["handles"]}
    for handle in handles:
        was = old[handle["id"]]
        moved = np.linalg.norm(np.subtract(handle["anchor"]["offset"], was["anchor"]["offset"])) * 1000
        travels = ", ".join(f"{d['parameter']} {w['travel'] * 1000:.1f} -> {d['travel'] * 1000:.1f} mm"
                            for d, w in zip(handle["drives"], was["drives"]))
        print(f"{handle['id']}: anchor moved {moved:.1f} mm; {travels}")
    build["face"]["handles"] = base["handles"] = handles
    # As `build.py` and `manifests.py` write them.
    for name, data, indent in ((BUILD, build, 1), (BASE, base, 2)):
        with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
            json.dump(data, f, indent=indent)


if __name__ == "__main__":
    main()
