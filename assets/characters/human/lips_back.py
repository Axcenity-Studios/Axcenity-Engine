"""Brings the rest face's lips back toward the teeth.

MakeHuman's lips stand well in front of its teeth: at rest the line where
they meet is 7 mm ahead of the upper teeth's front and 10 mm ahead of the
lower's, with the lips' inner sides several millimetres of air in front
of them. So in an open mouth seen from three-quarters the near lips' inner
walls hid the front teeth, and the lips stood forward of the photographs
(the facial expressions thread, 2026-12-30). This moves the lips back
`SHARE` of that lead: each corner of the upper lip by `SHARE` x
`UPPER_LEAD`, of the lower lip (the skin the jaw carries) by `SHARE` x
`LOWER_LEAD`, fading out up the skin to below the nose, down to the chin
and past the mouth's corners. A corner never goes closer than `CLEAR` to
the teeth in front of it, and nothing already behind them moves. The
teeth and the tongue stay as they are (MakeHuman's own), and so do the
shapes: every expression moves the lips as before, from further back.

Previews (2026-12-30): a third of the lead keeps a natural profile (both
lips about 6 mm behind the nose's tip to the chin) and shows the front
teeth from three-quarters; two thirds tucked the lower lip in behind the
line from under the nose to the chin, and a laugh's upper lip met the
front teeth.

The normals keep their own smoothing and turn only as the surface does
(each corner's old normal plus the change in its triangles' normal).

    python lips_back.py            (no Blender needed)
    python lips_back.py --check

The facial hair (`beards.py`'s moustache and short beard, grown over the
skin) moves with the skin under it: each shell corner and each strand
point by the move of the nearest body corners (`FACIAL_HAIR`), so the
moustache stays on the upper lip (it would otherwise stand up to 2.5 mm
off it).

Run it after the face's shape steps (`face_shapes.py`, `awake.py`, ...,
`mouth_inside.py`) and before `wrinkles.py` and `default_model.py`. It
rewrites `HumanParts.glb` and the facial hair in place and marks them
(`extras.axcenity_lips_back` on the armature and on the hair's
materials), so a second run changes nothing.
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from brows import write_positions  # noqa: E402
from glb import Glb  # noqa: E402
from hair_strands import read_groom, small_groom  # noqa: E402
from refine import BODY, armature, normals_of, read  # noqa: E402
from scipy.spatial import cKDTree  # noqa: E402

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_lips_back", 1
#: The share of the lips' lead over the teeth they move back.
SHARE = 1.0 / 3.0
#: How far (metres) the lips' meeting line stands in front of the upper
#: and the lower teeth at rest, in the middle.
UPPER_LEAD, LOWER_LEAD = 0.007, 0.010
#: Where the move fades (rest metres): up to below the nose (full to
#: `UP_FULL`, none from `UP_NONE`), down to the chin (none below
#: `DOWN_NONE`, full from `DOWN_FULL`) and out past the corners (full
#: within `ACROSS_FULL` of the middle, none past `ACROSS_NONE`).
UP_FULL, UP_NONE = 1.583, 1.593
DOWN_NONE, DOWN_FULL = 1.538, 1.551
ACROSS_FULL, ACROSS_NONE = 0.022, 0.034
#: The closest a lip comes to the teeth in front of them.
CLEAR = 0.0012
#: The teeth's height that parts the upper row from the lower, and the jaw
#: bone's weight on the lower lip's middle (a corner with as much or more
#: is all lower lip).
ROWS_PART, JAW_FULL = 1.571, 0.85
#: The facial hair grown over the skin (folders under `hair/`), and how
#: many of the nearest body corners each of its points follows.
FACIAL_HAIR = ("moustache", "beard_short")
NEAREST = 4


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def moved(model):
    """The Body's rest corners moved back, and their normals."""
    def mesh(name):
        return next(m for m in model.json["meshes"] if m.get("name") == name)

    primitive = mesh(BODY)["primitives"][0]
    attributes = primitive["attributes"]
    points = read(model, attributes["POSITION"]).astype(np.float64)
    normals = read(model, attributes["NORMAL"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    teeth = read(model, mesh("Teeth")["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    # Each row's front along the face (by the distance from the middle).
    across = np.arange(0.0, ACROSS_NONE + 0.002, 0.002)

    def fronts(row):
        out = []
        for x in across:
            near = row[np.abs(np.abs(row[:, 0]) - x) < 0.0015]
            out.append(near[:, 2].max() if len(near) else np.nan)
        out = np.array(out)
        good = ~np.isnan(out)
        return np.interp(across, across[good], out[good])

    upper, lower = fronts(teeth[teeth[:, 1] > ROWS_PART]), fronts(teeth[teeth[:, 1] <= ROWS_PART])
    joints = read(model, attributes["JOINTS_0"]).astype(np.int64)
    weights = read(model, attributes["WEIGHTS_0"]).astype(np.float64)
    jaw = model.joint_names().index("Jaw")
    on_jaw = np.clip((weights * (joints == jaw)).sum(axis=1) / JAW_FULL, 0.0, 1.0)
    x, y, z = np.abs(points[:, 0]), points[:, 1], points[:, 2]
    front = (1 - on_jaw) * np.interp(x, across, upper) + on_jaw * np.interp(x, across, lower)
    ahead = (z > front + 0.0005) & (y > DOWN_NONE - 0.005) & (y < UP_NONE + 0.005)
    lead = ((1 - on_jaw) * (1 - smooth(UP_FULL, UP_NONE, y)) * UPPER_LEAD
            + on_jaw * smooth(DOWN_NONE, DOWN_FULL, y) * LOWER_LEAD)
    back = SHARE * lead * (1 - smooth(ACROSS_FULL, ACROSS_NONE, x)) * ahead
    new_z = np.where(ahead, np.maximum(z - back, front + CLEAR), z)
    out = points.copy()
    out[:, 2] = new_z
    turned = normals + normals_of(out, triangles, len(points)) - normals_of(points, triangles, len(points))
    turned /= np.maximum(np.linalg.norm(turned, axis=1, keepdims=True), 1e-20)
    changed = np.abs(new_z - z) > 1e-7
    normals_out = np.where(changed[:, None], turned, normals)
    report = {"corners": int(changed.sum()), "most_mm": round(float((z - new_z).max()) * 1000, 2),
              "held_by_teeth": int((ahead & (z - back < front + CLEAR)).sum())}
    return attributes, points, out, normals_out, report


def follow(rest, moved_points, places):
    """`places` moved as the nearest body corners moved (by their distance)."""
    distances, nearest = cKDTree(rest).query(places, k=NEAREST)
    weights = 1.0 / np.maximum(distances, 1e-5)
    weights /= weights.sum(axis=1, keepdims=True)
    return places + ((moved_points - rest)[nearest] * weights[:, :, None]).sum(axis=1)


def move_facial_hair(folder, rest, moved_points):
    """Each facial hair's shell and strands moved with the skin."""
    report = {}
    for name in FACIAL_HAIR:
        path = next(os.path.join(folder, name, f) for f in os.listdir(os.path.join(folder, name)) if f.endswith(".glb"))
        model = Glb(path)
        if any((m.get("extras") or {}).get(MARK) for m in model.json["materials"]):
            continue
        most = 0.0
        for mesh in model.json["meshes"]:
            for primitive in mesh["primitives"]:
                attributes = primitive["attributes"]
                points = read(model, attributes["POSITION"]).astype(np.float64)
                out = follow(rest, moved_points, points)
                triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
                normals = read(model, attributes["NORMAL"]).astype(np.float64)
                turned = normals + normals_of(out, triangles, len(points)) - normals_of(points, triangles, len(points))
                turned /= np.maximum(np.linalg.norm(turned, axis=1, keepdims=True), 1e-20)
                write_positions(model, attributes["POSITION"], out)
                write_normals(model, attributes["NORMAL"], turned)
                most = max(most, float(np.abs(out - points).max()))
        for material in model.json["materials"]:
            material.setdefault("extras", {})[MARK] = VERSION
        model.write(path)
        groom = path[: -len(".glb")] + ".groom"
        if os.path.exists(groom):
            first, places, widths, attributes = read_groom(open(groom, "rb").read())
            with open(groom, "wb") as file:
                file.write(small_groom(first, follow(rest, moved_points, places.astype(np.float64)).astype(np.float32),
                                       widths, attributes))
        report[name] = round(most * 1000, 2)
    return report


def write_normals(model, accessor_index, normals):
    """Writes `normals` over the accessor's own bytes (float normals)."""
    accessor = model.json["accessors"][accessor_index]
    if accessor["componentType"] != 5126:
        raise ValueError("the Body's normals aren't floats")
    view = model.json["bufferViews"][accessor["bufferView"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    stride = view.get("byteStride", 12)
    data = bytearray(model.bin)
    values = normals.astype(np.float32)
    if stride == 12:
        data[start:start + values.nbytes] = values.tobytes()
    else:
        for i, n in enumerate(values):
            data[start + i * stride:start + i * stride + 12] = n.tobytes()
    model.bin = bytes(data)


def change(path, hair, check=False):
    model = Glb(path)
    extras = armature(model).get("extras") or {}
    if extras.get(MARK, 0) >= VERSION:
        return None
    if extras.get(MARK):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    if check:
        return {"todo": True}
    attributes, rest, points, normals, report = moved(model)
    report["facial_hair_most_mm"] = move_facial_hair(hair, rest, points)
    write_positions(model, attributes["POSITION"], points)
    write_normals(model, attributes["NORMAL"], normals)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report["bytes"] = model.write(path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--hair", default=os.path.join(HERE, "hair"), help="the hairstyles' folder")
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    report = change(os.path.join(args.folder, PARTS), args.hair, check=args.check)
    if report is None:
        print(f"lips_back: {PARTS}'s lips are already back")
        return
    if args.check:
        print(f"lips_back: {PARTS}'s lips still stand where MakeHuman put them")
        sys.exit(1)
    print("lips_back:", json.dumps(report))


if __name__ == "__main__":
    main()
