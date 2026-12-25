"""Draws a garment's loose back and sides in nearer the body.

The default shirt came from MakeHuman's casual suit with a loose cut: it
hangs 3 to 4 cm off the back at rest (2 to 3 cm by the shoulder blades,
up to 6 cm at the small of the back) and 1 cm off the front. In a sprint
or a landing the body's moves stretch its back, and that slack showed as
lumps and creases between the shoulder blades (Paul, 2026-12-24); the
cloth's ties to the skin pull it in only where the shirt is stretched.
Paul chose to refit it closer (2026-12-25).

For each garment it lists (`ITEMS`), each corner of the torso (less than
`ARM` of its weight on an arm) is bound to the nearest point of the
body's skin at rest, as `wardrobe_shapes.py` binds them. Where it stands
more than `EASE` off the skin, it moves toward that point until it
stands off `EASE` plus `KEEP` of what was beyond: 32 mm becomes 10 mm,
50 mm 13 mm. Far enough in front of the body (`FRONT`) it moves less,
easing over `FADE`, so the front keeps its own fit; so do the corners
above `COLLAR` (the collar) and near an arm. A corner further off still
moves further in, so a pocket or a placket stays over the cloth it lies
on. The moves are then averaged with their neighbours' `ROUNDS` times
(corners at one place in the file are one), so no fold or step is drawn
in where the cut changes; no move is longer than the room the corner
had beyond `EASE`, in the muscular and heavy builds and with the
sliders that swell the arms, shoulders, chest and back too (`BUILDS`),
so nothing is drawn into the skin. Weights, texture coordinates and
normals stay as they are. The body's slider shapes are carried again afterwards
(`wardrobe_shapes.carry`), from the new places.

    python garment_refit.py    (no Blender needed)
    python garment_refit.py --check

It rewrites each garment's file in place and marks its mesh
(`extras.axcenity_refit`), so a second run changes nothing. Run it after
`wardrobe_shapes.py` (before or after `armhole_weights.py`: it moves
corners and leaves weights alone), then `../shipped_versions.py`.
"""

import argparse
import copy
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import wardrobe_shapes  # noqa: E402
from knuckles import File  # noqa: E402

ITEMS = ("wardrobe/male-casualsuit01-shirt/MaleCasualsuit01Shirt.glb",)
ARMS = ("LeftShoulder", "RightShoulder", "LeftUpperArm", "RightUpperArm",
        "LeftUpperArmTwist", "RightUpperArmTwist", "LeftLowerArm", "RightLowerArm",
        "LeftHand", "RightHand")
#: Metres a corner stands off the skin before it is drawn in, and how
#: much of what is beyond it is kept.
EASE, KEEP = 0.006, 0.15
#: A corner with more of its weight than this on an arm keeps its place;
#: one with half of it moves fully.
ARM, ARM_FADE = 0.6, 0.1
#: The file faces +Z: corners further forward than `FRONT` (metres from
#: the body's middle) ease out of the move over `FADE`.
FRONT, FADE = 0.0, 0.06
#: Corners above this (metres) are the collar's and keep their place,
#: easing over `FADE`.
COLLAR = 1.44
ROUNDS = 8
#: The builds a corner must keep `EASE` off the skin in as well: its own
#: shape and the body's of each name, at full weight (the muscular and
#: heavy bodies, and the sliders that swell the arms, shoulders, chest
#: and back under a shirt: the cast's brawny man's arm showed through it
#: in the stride with the body's build alone checked).
BUILDS = ("Masculine_Muscle_Up", "Masculine_Fat_Up", "Masculine_Muscle_Up_Fat_Up",
          "Body_Torso_Muscle_Pectoral_Incr", "Body_Torso_Muscle_Dorsi_Incr", "Body_Torso_Vshape_Incr",
          "Body_Upperarm_Muscle_Incr_Left", "Body_Upperarm_Muscle_Incr_Right",
          "Body_Upperarm_Shoulder_Muscle_Incr_Left", "Body_Upperarm_Shoulder_Muscle_Incr_Right",
          "Body_Upperarm_Fat_Incr_Left", "Body_Upperarm_Fat_Incr_Right")
MARK, VERSION = "axcenity_refit", 1


def smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3 - 2 * x)


def arm_share(names, joints, weights):
    """How much of each corner's weight is on an arm."""
    arm = np.array([name in ARMS for name in names])
    return (weights * arm[joints.astype(np.int64)]).sum(axis=1) / np.maximum(weights.sum(axis=1), 1e-9)


def stand_off(skin, points):
    """Each point's nearest point of the skin, and how far that is."""
    corners, place = skin.bind(points)
    at = (skin.points[corners] * place[:, :, None]).sum(axis=1)
    return at, np.linalg.norm(at - points, axis=1)


def refit(skin, points, triangles, on_arm, builds=()):
    """Each corner's move toward the skin. `builds` are the other bodies
    it must keep its room on: (that body's skin, the corners' places on
    it)."""
    at, gap = stand_off(skin, points)
    toward = at - points
    wanted = np.where(gap > EASE, EASE + (gap - EASE) * KEEP, gap)
    middle = np.median(skin.points[:, 2])
    share = (smooth((ARM - on_arm) / ARM_FADE)
             * smooth((FRONT + FADE - (points[:, 2] - middle)) / FADE)
             * smooth((COLLAR - points[:, 1]) / FADE))
    move = toward * ((gap - wanted) / np.maximum(gap, 1e-9) * share)[:, None]
    # Corners at one place are one, and the moves are averaged over them.
    places = {}
    place_of = np.array([places.setdefault(tuple(np.round(p, 5)), len(places)) for p in points])
    count = len(places)
    around = [set() for _ in range(count)]
    for triangle in triangles:
        for a, b in ((0, 1), (1, 2), (2, 0)):
            x, y = place_of[triangle[a]], place_of[triangle[b]]
            around[x].add(y)
            around[y].add(x)
    shared = np.bincount(place_of, minlength=count).astype(float)
    moves = np.zeros((count, 3))
    np.add.at(moves, place_of, move)
    moves /= shared[:, None]
    neighbours = [np.array(sorted(n)) for n in around]
    for _ in range(ROUNDS):
        moves = np.array([0.5 * moves[i] + 0.5 * moves[n].mean(axis=0) if len(n) else moves[i]
                          for i, n in enumerate(neighbours)])
    # No corner is drawn nearer the skin than `EASE`, or nearer than it
    # stood, in any build: a move longer than the room it had is cut back.
    moves = moves[place_of]
    room = np.maximum(gap - EASE, 0.0)
    for body, placed in builds:
        room = np.minimum(room, np.maximum(stand_off(body, placed)[1] - EASE, 0.0))
    length = np.linalg.norm(moves, axis=1)
    moves *= (np.minimum(length, room) / np.maximum(length, 1e-9))[:, None]
    return moves, gap


def builds_of(skin, model, mesh, primitive, points):
    """Each build the garment is checked in: the body's skin in it, and
    the garment's corners in it (by the garment's own shape where it has
    one, as for the muscular and heavy bodies, else carried from the skin
    as `wardrobe_shapes.carry` gives a slider's shape)."""
    names = (mesh.get("extras") or {}).get("targetNames") or []
    corners, place = skin.bind(points)
    out = []
    for name in BUILDS:
        if name not in skin.builds:
            continue
        body = copy.copy(skin)
        body.points = skin.points + skin.builds[name]
        if name.startswith(wardrobe_shapes.CARRIED) or name not in names:
            moves = (skin.builds[name][corners] * place[:, :, None]).sum(axis=1)
        else:
            moves = model.read(primitive["targets"][names.index(name)]["POSITION"]).astype(float)
        out.append((body, points + moves))
    return out


def refit_file(skin, path, check=False):
    """Does it to one garment file: (corners moved, median stand-off of the
    back before and after, mm), or None if it was done."""
    model = File(path)
    if any((mesh.get("extras") or {}).get(MARK, 0) >= VERSION for mesh in model.json["meshes"]):
        return None
    if check:
        return -1
    names = [model.json["nodes"][i]["name"] for i in model.json["skins"][0]["joints"]]
    report = None
    for mesh in model.json["meshes"]:
        for primitive in mesh["primitives"]:
            attributes = primitive["attributes"]
            points = model.read(attributes["POSITION"]).astype(float)
            on_arm = arm_share(names, model.read(attributes["JOINTS_0"]),
                               model.read(attributes["WEIGHTS_0"]).astype(float))
            triangles = model.read(primitive["indices"]).reshape(-1, 3)
            builds = builds_of(skin, model, mesh, primitive, points)
            moves, gap = refit(skin, points, triangles, on_arm, builds)
            back = (on_arm < 0.3) & (points[:, 2] < -0.05)
            model.put(attributes["POSITION"], (points + moves).astype(np.float32))
            moved = np.linalg.norm(moves, axis=1) > 1e-4
            _, after = refit(skin, points + moves, triangles, on_arm)
            report = (int(moved.sum()), np.median(gap[back]) * 1000, np.median(after[back]) * 1000)
        mesh.setdefault("extras", {})[MARK] = VERSION
    model.write()
    wardrobe_shapes.carry(skin, path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder")
    parser.add_argument("--check", action="store_true", help="say what is still to do and change nothing")
    args = parser.parse_args()
    parts = os.path.join(args.folder, wardrobe_shapes.PARTS_FILE)
    skin = wardrobe_shapes.Skin(parts)
    skin.builds = {name: moves for name, (moves, _) in wardrobe_shapes.Skin(parts, prefixes=BUILDS).shapes.items()
                   if name in BUILDS}
    todo = False
    for item in ITEMS:
        done = refit_file(skin, os.path.join(args.folder, item), check=args.check)
        if done is None:
            continue
        if done == -1:
            todo = True
            print(f"garment refit: {item} still has its loose cut")
            continue
        moved, before, after = done
        print(f"garment refit: {item}: {moved} corners, the back {before:.0f} mm off the skin, now {after:.0f} mm")
    if args.check and todo:
        sys.exit(1)


if __name__ == "__main__":
    main()
