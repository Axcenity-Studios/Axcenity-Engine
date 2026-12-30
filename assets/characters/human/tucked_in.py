"""Gives a top a `Tucked_In` blend shape: its cloth below the trousers'
waistband laid close to the skin, so tucked in it goes inside them.

The tucked T-shirt (`t-shirt_basic_tucked`) stands 7 to 19 mm off the
skin where its hem goes into the trousers (`hem_length.py` slid it down
as far off the skin as it was, and `OUT` more), and the light jeans'
waistband 5 to 6 mm: the shirt lay outside the waistband, and where the
jeans hide it (their cover map, which stops a little under their edge,
`avatar` `tucked_into`) it was cut off in ragged drips over it at the
back, most mid-stride (2026-12-29). Laid as snug in the file (as the navy
shirt is, `hem_length.py`'s `SNUG`) the T-shirt let the underwear's
waistband through it worn over underwear alone (the fit gate, the boxer
and sports briefs, 11 to 15 mm). So the snug fit is a shape, which
`avatar` turns on only while the top is tucked into a bottom
(`axcenity_assets::TUCKED_IN_SHAPE`).

For each garment it lists (`ITEMS`), each corner of the torso (not the
sleeves: corners with any weight on an arm bone stay) below a height (on
the body as its file is made, lower at the front) comes in along the skin's normal to `ROOM`
off the skin, eased back to where it is over a height above it. A corner
already that close stays. The shape moves no normals.

    python -I tucked_in.py            (no Blender needed)
    python -I tucked_in.py --check

It rewrites each garment's file in place, after `hem_length.py` and
`garment_room.py` (it reads the shirt as they leave it; run again after
them, it makes the same shape). Then `../shipped_versions.py`.
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import wardrobe_shapes  # noqa: E402
from glb import Glb  # noqa: E402
from hem_length import ARMS, at, skin_normals, smooth  # noqa: E402

#: Each garment, the height (metres) below which it lies at `ROOM` at the
#: back and the sides and the one at the front, and over what height
#: above that it eases back. The light jeans' waistband is at 1.00 m at
#: the back, the dark jeans' at 1.00 to 1.03 m: from 0.99 m up the shirt
#: over the waistband keeps its own room (snug to 1.03 m it left gaps of
#: skin over the waistband at the back crouching). At the front the light
#: jeans' is at 0.98 m, and the shirt didn't drip over it: snug there
#: too, a line of skin showed between them running and crouching, where
#: one looks down past the waistband.
ITEMS = {"wardrobe/t-shirt_basic_tucked/TShirtBasicTucked.glb": (0.99, 0.95, 0.03)}
#: How far round from the front (the cosine of the angle about the body's
#: middle) the front's height holds, and over how much it turns to the
#: back's.
FRONT, TURN = 0.3, 0.6
#: How far off the skin (metres) the cloth lies there: inside a waistband
#: 5 mm off it (`garment_room.py`'s room).
ROOM = 0.004
SHAPE = "Tucked_In"
#: Moves smaller than this (metres) aren't kept.
LEAST = 1e-5


def snug_moves(skin, normals, glb, mesh, back, front, fade):
    """How far each corner of `mesh` moves (file metres) in the shape."""
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    points = wardrobe_shapes.read(glb, attributes["POSITION"]).astype(np.float64)
    joints = wardrobe_shapes.read(glb, attributes["JOINTS_0"]).astype(np.int64)
    weights = wardrobe_shapes.read(glb, attributes["WEIGHTS_0"]).astype(np.float64)
    node = next(n for n in glb.json["nodes"] if n.get("mesh") == glb.json["meshes"].index(mesh) and "skin" in n)
    bones = [glb.json["nodes"][j].get("name", "") for j in glb.json["skins"][node["skin"]]["joints"]]
    on_arm = np.zeros(len(points), dtype=bool)
    for k, name in enumerate(bones):
        if any(a in name for a in ARMS):
            on_arm |= ((joints == k) & (weights > 0)).any(axis=1)
    moves = np.zeros_like(points)
    low = ~on_arm & (points[:, 1] < max(back, front) + fade)
    corners, places = skin.bind(points[low])
    on = at(skin.points, corners, places)
    # The body's middle round the waist, and how much each place faces
    # the front (+Z).
    waist = skin.points[(skin.points[:, 1] > 0.95) & (skin.points[:, 1] < 1.05)]
    middle = np.median(waist, axis=0)
    out = on[:, [0, 2]] - middle[[0, 2]]
    facing = out[:, 1] / (np.linalg.norm(out, axis=1) + 1e-12)
    line = back + (front - back) * smooth((facing - FRONT) / TURN)
    n = at(normals, corners, places)
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    off = ((points[low] - on) * n).sum(axis=1)
    loose = smooth((on[:, 1] - line) / fade)
    wanted = np.where(off > ROOM, ROOM + (off - ROOM) * loose, off)
    moves[low] = n * (wanted - off)[:, None]
    return moves


def has_shape(glb):
    return any(SHAPE in ((mesh.get("extras") or {}).get("targetNames") or []) for mesh in glb.json["meshes"])


def give(skin, normals, path, back, front, fade):
    """Gives the file at `path` its shape: (corners moved, the most, mm)."""
    glb = Glb(path)
    moved = most = 0
    for mesh in glb.json["meshes"]:
        if "skin" not in next((n for n in glb.json["nodes"] if n.get("mesh") == glb.json["meshes"].index(mesh)), {}):
            continue
        moves = snug_moves(skin, normals, glb, mesh, back, front, fade)
        length = np.linalg.norm(moves, axis=1)
        keep = length > LEAST
        names = mesh.setdefault("extras", {}).setdefault("targetNames", [])
        primitive = mesh["primitives"][0]
        targets = primitive.setdefault("targets", [])
        target = {"POSITION": wardrobe_shapes.add_sparse(glb, moves, keep)}
        if targets and all("NORMAL" in t for t in targets):
            target["NORMAL"] = wardrobe_shapes.add_sparse(glb, np.zeros_like(moves), np.zeros(len(moves), bool))
        if SHAPE in names:
            targets[names.index(SHAPE)] = target
        else:
            targets.append(target)
            names.append(SHAPE)
        mesh["weights"] = [0.0] * len(names)
        moved += int(keep.sum())
        most = max(most, float(length.max()) * 1000)
    glb.write(path)
    return moved, most


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder")
    parser.add_argument("--check", action="store_true", help="fail if a garment listed lacks the shape")
    args = parser.parse_args()
    paths = {os.path.join(args.folder, item): rule for item, rule in ITEMS.items()}
    if args.check:
        todo = [path for path in paths if not has_shape(Glb(path))]
        for path in todo:
            print(f"{os.path.relpath(path, args.folder)} has no {SHAPE}")
        sys.exit(1 if todo else 0)
    skin = wardrobe_shapes.Skin(os.path.join(args.folder, wardrobe_shapes.PARTS_FILE))
    normals = skin_normals(skin)
    for path, (back, front, fade) in paths.items():
        moved, most = give(skin, normals, path, back, front, fade)
        print(f"tucked in: {os.path.relpath(path, args.folder)}: {moved} corners, at most {most:.1f} mm")


if __name__ == "__main__":
    main()
