"""Adds `Lips_Up`: both lips raised over the teeth, for speech.

At rest MakeHuman's lips meet at the height of the upper teeth's edge
(about 1.5675 m on the masculine body, the edge 1.5678) and the lower lip's
top lies 2.6 mm below the lower teeth's edge. A person's lips meet a little
above the upper edge, so in speech the upper teeth show and the lower ones
only on wide vowels; ours did the reverse: in a filmed line the lower row
showed in nearly every frame and the upper row in none (the facial
expressions thread, 2026-12-30, measured by a front raster of the teeth
seen between the lips: with the jaw at 0.3 the upper teeth showed 0 mm2
and the lower 112 mm2).

`Lips_Up` moves the lips, the skin round them and the lining just behind
them up `LIFT`, full over the lips and fading up to below the nose
(`UP_FULL`, `UP_NONE`), down to the chin (`DOWN_NONE`, `DOWN_FULL`), out
past the corners (`ACROSS_FULL`, `ACROSS_NONE`) and back into the mouth
(`BACK_NONE`, `BACK_FULL`). With 2.5 mm the same jaw shows 48 mm2 of upper
teeth and 36 of lower, and a small opening 42 and 13; 1.5 and 2 mm still
showed more lower than upper. Speech drives it while a line plays
(`anim` `face_world::speak_over`). Moving the rest lips instead lifted
every expression's lips too, and the smiles showed a red strip of the
upper lip's inside above the teeth, or with their raise lowered, the lower
lip over the upper teeth.

The shape's normals turn only as the surface does, and the moustache and
short beard get the shape too, moving with the skin under them (as in
`lips_back.py`).

    python lips_up.py            (no Blender needed)
    python lips_up.py --check

Run it after the face's shape steps and `manifests.py`, before
`default_model.py`. It adds the shape to `HumanParts.glb` and the facial
hair, puts it in `Human.build.json`'s face controls and the hair's
`fit.follows`, and marks them (`extras.axcenity_lips_up` on the armature
and on the hair's materials), so a second run changes nothing.
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from lips_back import FACIAL_HAIR, follow, smooth  # noqa: E402
from refine import BODY, Writer, armature, normals_of, read  # noqa: E402

PARTS, DATA = "HumanParts.glb", "Human.build.json"
SHAPE = "Lips_Up"
MARK, VERSION = "axcenity_lips_up", 1
#: How far (metres) the lips go up.
LIFT = 0.0025
#: Where the move fades (rest metres): full from `DOWN_FULL` up to
#: `UP_FULL`, none below `DOWN_NONE` (the chin) or above `UP_NONE` (under
#: the nose); full within `ACROSS_FULL` of the middle, none past
#: `ACROSS_NONE`; none behind `BACK_NONE` (deep in the mouth), full in
#: front of `BACK_FULL`.
DOWN_NONE, DOWN_FULL = 1.536, 1.554
UP_FULL, UP_NONE = 1.580, 1.597
ACROSS_FULL, ACROSS_NONE = 0.030, 0.050
BACK_NONE, BACK_FULL = 0.118, 0.138


def share(points):
    """How much of `LIFT` each rest corner takes."""
    x, y, z = np.abs(points[:, 0]), points[:, 1], points[:, 2]
    return (smooth(DOWN_NONE, DOWN_FULL, y) * (1 - smooth(UP_FULL, UP_NONE, y))
            * (1 - smooth(ACROSS_FULL, ACROSS_NONE, x)) * smooth(BACK_NONE, BACK_FULL, z))


def turned_by(points, out, normals, triangles):
    """How far each corner's normal turns as `points` become `out`."""
    turned = normals + normals_of(out, triangles, len(points)) - normals_of(points, triangles, len(points))
    turned /= np.maximum(np.linalg.norm(turned, axis=1, keepdims=True), 1e-20)
    changed = np.abs(out - points).max(axis=1) > 1e-7
    return np.where(changed[:, None], turned - normals, 0.0)


def add_shape(model, mesh, moves, normal_moves):
    """Appends `SHAPE` to `mesh` with its moves and its normals' turns."""
    primitive = mesh["primitives"][0]
    names = (mesh.get("extras") or {}).get("targetNames") or []
    if SHAPE in names:
        raise ValueError(f"{mesh.get('name')} already has {SHAPE}")
    writer = Writer(model)
    target = {"POSITION": writer.delta(moves, bounds=True)}
    if "NORMAL" in (primitive.get("targets") or [{}])[0]:
        target["NORMAL"] = writer.delta(normal_moves)
    primitive.setdefault("targets", []).append(target)
    names.append(SHAPE)
    writer.done()
    mesh.setdefault("extras", {})["targetNames"] = names
    mesh["weights"] = [0.0] * len(primitive["targets"])


def lips_up_body(model):
    """The Body's rest corners and where `Lips_Up` takes them."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == BODY)
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    points = read(model, attributes["POSITION"]).astype(np.float64)
    normals = read(model, attributes["NORMAL"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    out = points.copy()
    out[:, 1] += LIFT * share(points)
    add_shape(model, mesh, out - points, turned_by(points, out, normals, triangles))
    report = {"corners": int((np.abs(out - points).max(axis=1) > 1e-7).sum()),
              "most_mm": round(float((out - points)[:, 1].max()) * 1000, 2)}
    return points, out, report


def lips_up_facial_hair(folder, rest, moved_points):
    """Each facial hair's shell gets the shape, moving with the skin."""
    report = {}
    for name in FACIAL_HAIR:
        here = os.path.join(folder, name)
        path = next(os.path.join(here, f) for f in os.listdir(here) if f.endswith(".glb"))
        model = Glb(path)
        if any((m.get("extras") or {}).get(MARK) for m in model.json["materials"]):
            continue
        most = 0.0
        for mesh in model.json["meshes"]:
            primitive = mesh["primitives"][0]
            attributes = primitive["attributes"]
            points = read(model, attributes["POSITION"]).astype(np.float64)
            out = follow(rest, moved_points, points)
            triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
            normals = read(model, attributes["NORMAL"]).astype(np.float64)
            add_shape(model, mesh, out - points, turned_by(points, out, normals, triangles))
            most = max(most, float(np.abs(out - points).max()))
        for material in model.json["materials"]:
            material.setdefault("extras", {})[MARK] = VERSION
        model.write(path)
        item = next(os.path.join(here, f) for f in os.listdir(here) if f.endswith(".item.json"))
        with open(item, encoding="utf-8") as file:
            data = json.load(file)
        follows = data["fit"]["follows"]
        if SHAPE not in follows:
            follows.append(SHAPE)
        with open(item, "w", encoding="utf-8", newline="\n") as file:
            json.dump(data, file, indent=2)
            file.write("\n")
        report[name] = round(most * 1000, 2)
    return report


def change(folder, hair, check=False):
    path = os.path.join(folder, PARTS)
    model = Glb(path)
    extras = armature(model).get("extras") or {}
    if extras.get(MARK, 0) >= VERSION:
        return None
    if extras.get(MARK):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    if check:
        return {"todo": True}
    rest, moved_points, report = lips_up_body(model)
    report["facial_hair_most_mm"] = lips_up_facial_hair(hair, rest, moved_points)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report["bytes"] = model.write(path)
    data_path = os.path.join(folder, DATA)
    with open(data_path, encoding="utf-8") as file:
        data = json.load(file)
    controls = data["face"]["controls"]
    if SHAPE not in controls:
        data["face"]["controls"] = sorted([*controls, SHAPE])
    with open(data_path, "w", encoding="utf-8", newline="\n") as file:
        json.dump(data, file, indent=1)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--hair", default=os.path.join(HERE, "hair"), help="the hairstyles' folder")
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    report = change(args.folder, args.hair, check=args.check)
    if report is None:
        print(f"lips_up: {PARTS} already has {SHAPE}")
        return
    if args.check:
        print(f"lips_up: {PARTS} has no {SHAPE} yet")
        sys.exit(1)
    print("lips_up:", json.dumps(report))


if __name__ == "__main__":
    main()
