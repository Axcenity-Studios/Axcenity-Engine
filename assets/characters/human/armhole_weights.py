"""Widens the change from sleeve to back in a shirt's skin weights behind
each armpit.

Behind the armpit, the default shirt stands 3 to 4 cm off the skin, and
its weights there go from the upper chest to the upper arm over a few
centimetres, as the body's own do. The body's skin can turn that sharply
without trouble because it lies on the bones. Cloth that far off the
skin, turned that sharply, folds over itself. As the arm swings back in
the jog, the shirt there folded into jagged flaps with a dark slit
between them (Paul, 2026-12-24: "the left rear shoulder seam still
pinches slightly when the arm swings back"). The slit is that fold. It
is not a gap: the shirt has no open edge there.

For each garment it lists (`ITEMS`), this finds the corners behind the
body (`BACK`: the file faces +Z) and to the side of it (`SIDE`) whose
weights are part arm and part body (the collarbone, the upper arm and
its twist bone together between `MIXED` and 1 - `MIXED`), and the
corners up to `RINGS` sides from them toward the back. Their weights are
averaged with their neighbours' `ROUNDS` times over (corners at one
place in the file are one), so the change from sleeve to back spreads
over a wider band. The front of the armhole and everything else keep
their weights, and no corner moves at rest.

    python armhole_weights.py            (no Blender needed)
    python armhole_weights.py --check

It rewrites each garment's file in place and marks its mesh
(`extras.axcenity_armholes`), so a second run changes nothing. Run it
after `wardrobe.py`, then `../shipped_versions.py`.
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402

ITEMS = ("wardrobe/male-casualsuit01-shirt/MaleCasualsuit01Shirt.glb",)
ARM = ("LeftShoulder", "LeftUpperArm", "LeftUpperArmTwist",
       "RightShoulder", "RightUpperArm", "RightUpperArmTwist")
#: A corner with less than this of its weight on the arm, or more than
#: 1 minus it, isn't part of the change.
MIXED = 0.05
#: Behind the body (z below this, metres) and to the side of it (|x|
#: above this).
BACK, SIDE = -0.035, 0.1
#: How many sides out from the change the band reaches, and how far in
#: front of `BACK` it may go doing so.
RINGS, REACH = 3, 0.005
#: How many times the band's weights are averaged with their neighbours'
#: (half their own, half their neighbours').
ROUNDS = 12
#: Weights a corner carries at most (glTF's one set).
INFLUENCES = 4
MARK, VERSION = "axcenity_armholes", 1


def dense(joints, weights, count):
    """Each corner's weights as a row over all `count` joints."""
    rows = np.zeros((len(joints), count))
    for k in range(joints.shape[1]):
        np.add.at(rows, (np.arange(len(joints)), joints[:, k].astype(np.int64)), weights[:, k])
    return rows


def strongest(rows):
    """The `INFLUENCES` strongest joints of each row and their weights, summing to one."""
    joints = np.argsort(-rows, axis=1)[:, :INFLUENCES]
    weights = np.take_along_axis(rows, joints, axis=1)
    weights /= np.maximum(weights.sum(axis=1, keepdims=True), 1e-9)
    return joints, weights


def widen(points, rows, triangles, arm):
    """`rows` with the change from sleeve to back widened; and which corners changed."""
    # Corners at one place are one.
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
    at = np.zeros((count, 3))
    np.add.at(at, place_of, points)
    at /= shared[:, None]
    weights = np.zeros((count, rows.shape[1]))
    np.add.at(weights, place_of, rows)
    weights /= shared[:, None]
    on_arm = weights[:, arm].sum(axis=1)
    band = (on_arm > MIXED) & (on_arm < 1 - MIXED) & (at[:, 2] < BACK) & (np.abs(at[:, 0]) > SIDE)
    for _ in range(RINGS):
        grown = band.copy()
        for i in np.flatnonzero(band):
            for j in around[i]:
                if at[j, 2] < BACK + REACH:
                    grown[j] = True
        band = grown
    chosen = np.flatnonzero(band)
    for _ in range(ROUNDS):
        averaged = weights.copy()
        for i in chosen:
            averaged[i] = 0.5 * weights[i] + 0.5 * weights[list(around[i])].mean(axis=0)
        weights = averaged
    return weights[place_of], band[place_of]


def widen_file(path, check=False):
    """Does it to one garment file. Returns the corners changed, or None if it was done."""
    model = File(path)
    if any((mesh.get("extras") or {}).get(MARK, 0) >= VERSION for mesh in model.json["meshes"]):
        return None
    if check:
        return -1
    names = [model.json["nodes"][i]["name"] for i in model.json["skins"][0]["joints"]]
    arm = [names.index(name) for name in ARM if name in names]
    changed = 0
    for mesh in model.json["meshes"]:
        for primitive in mesh["primitives"]:
            attributes = primitive["attributes"]
            if "JOINTS_0" not in attributes or "indices" not in primitive:
                continue
            points = model.read(attributes["POSITION"]).astype(float)
            joints = model.read(attributes["JOINTS_0"]).copy()
            weights = model.read(attributes["WEIGHTS_0"]).astype(float)
            triangles = model.read(primitive["indices"]).reshape(-1, 3)
            rows, band = widen(points, dense(joints, weights, len(names)), triangles, arm)
            new_joints, new_weights = strongest(rows)
            joints[band] = new_joints[band]
            weights[band] = new_weights[band]
            model.put(attributes["JOINTS_0"], joints)
            model.put(attributes["WEIGHTS_0"], weights.astype(np.float32))
            changed += int(band.sum())
        mesh.setdefault("extras", {})[MARK] = VERSION
    model.write()
    return changed


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder")
    parser.add_argument("--check", action="store_true", help="say what is still to do and change nothing")
    args = parser.parse_args()
    todo = False
    for item in ITEMS:
        changed = widen_file(os.path.join(args.folder, item), check=args.check)
        if changed is None:
            continue
        if changed < 0:
            todo = True
            print(f"armhole weights: {item} still has its narrow change behind the armpits")
            continue
        print(f"armhole weights: {item}: {changed} corners")
    if args.check and todo:
        sys.exit(1)


if __name__ == "__main__":
    main()
