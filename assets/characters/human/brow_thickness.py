"""Adds the Brow thickness slider to the human base: two shapes on the
brows' cards and the slider that drives them.

Paul (2026-12-24, reviewing the faces) asked for a control of the brows'
thickness. The brows are hair cards hung on the skin (`brows.py`), each
painted with hair across its height, so a card made taller draws the
brow fuller. `Brows_Thicker` takes each card corner `THICKER` further from
the cards' middle line (the curve through them, the same one the face's
shapes hang them on, `face_shapes.along_line`), `Brows_Thinner` takes it
`THINNER` nearer, both up and down the face only: the brow keeps its
place, its length and its arch, and the expressions' moves add on top.

It writes the two shapes into `HumanParts.glb`'s `Brows` mesh (beside the
build's own, which drive the other sliders; the body gets them too, with
no moves, as a slider's shapes must be the body's) and the slider into
`Human.build.json` (`face.parameters`, in the Brows group), then
`manifests.py` puts it in the manifest. It marks the armature
(`extras.axcenity_brow_thickness`) and refuses a file it has changed:

    python brow_thickness.py      (no Blender needed)
    python brow_thickness.py --check

Run it after `face_shapes.py`, then `manifests.py`.
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from face_shapes import along_line  # noqa: E402
from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402

PARTS, DATA = "HumanParts.glb", "Human.build.json"
MARK, VERSION = "axcenity_brow_thickness", 1
MESH = "Brows"
THICKER, THINNER = 0.45, 0.35
SHAPES = ("Brows_Thinner", "Brows_Thicker")
PARAMETER = {
    "id": "brows_thickness", "group": "brows", "label": "Brow thickness",
    "about": "Brow thickness: from thin to full.", "level": "quick", "stem": "brows_thickness",
    "low": SHAPES[0], "high": SHAPES[1],
}


def thickness_shapes(points):
    """(thinner, thicker): each corner's move up or down from the cards'
    middle line."""
    away = points - along_line(points)
    away[:, [0, 2]] = 0.0
    return -THINNER * away, THICKER * away


def add_shapes(model, mesh_name, shapes):
    """Appends `shapes` ({name: moves}) to the mesh's own."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == mesh_name)
    primitive = mesh["primitives"][0]
    names = (mesh.get("extras") or {}).get("targetNames") or []
    normals = "NORMAL" in (primitive.get("targets") or [{}])[0]
    writer = Writer(model)
    for name, moves in shapes.items():
        target = {"POSITION": writer.delta(moves, bounds=True)}
        if normals:
            target["NORMAL"] = writer.delta(np.zeros_like(moves))
        primitive.setdefault("targets", []).append(target)
        names.append(name)
    writer.done()
    mesh.setdefault("extras", {})["targetNames"] = names
    mesh["weights"] = [0.0] * len(primitive["targets"])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the slider isn't there yet")
    args = parser.parse_args()
    parts, data_path = os.path.join(args.folder, PARTS), os.path.join(args.folder, DATA)
    model = Glb(parts)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has brow thickness version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done:
        raise SystemExit(f"{PARTS} already has the brows' thickness shapes (version {done}): build it again first")
    mesh = next(m for m in model.json["meshes"] if m.get("name") == MESH)
    points = read(model, mesh["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    thinner, thicker = thickness_shapes(points)
    add_shapes(model, MESH, dict(zip(SHAPES, (thinner, thicker))))
    # The body has the two shapes too, with no moves: a slider's shapes are
    # the body's, and each part carries the ones it has by name.
    body = next(m for m in model.json["meshes"] if m.get("name") == "Body")
    corners = read(model, body["primitives"][0]["attributes"]["POSITION"])
    add_shapes(model, "Body", {name: np.zeros((len(corners), 3)) for name in SHAPES})
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(parts)
    with open(data_path, encoding="utf-8") as f:
        data = json.load(f)
    specs = [p for p in data["face"]["parameters"] if p["id"] != PARAMETER["id"]]
    # After the brows' own sliders.
    last = max((k for k, p in enumerate(specs) if p["group"] == "brows"), default=len(specs) - 1)
    specs.insert(last + 1, dict(PARAMETER))
    data["face"]["parameters"] = specs
    with open(data_path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, indent=1)
    print(f"{MESH}: thinner up to {np.abs(thinner).max() * 1000:.1f} mm, thicker up to {np.abs(thicker).max() * 1000:.1f} mm")


if __name__ == "__main__":
    main()
