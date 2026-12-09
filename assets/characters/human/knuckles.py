"""Puts the four fingers' knuckle joints where a hand has them.

MakeHuman's base mesh carries its first finger joints (`finger-N-1`) at
the webs between the fingers, where the fingers leave the palm. A hand
doesn't bend there: the knuckle is the far end of the palm's bone, 10 to
13 mm nearer the wrist, under the bump on the back of the hand, and the
palm folds along the crease across it. With the joints at the webs the
first segments were two thirds as long as a hand's (index 29 mm where a
hand of that length has 42), so a finger reached 10 to 13 mm less far
round anything it held (Paul, 2026-12-08, on the pistol grip: his own
fingers wrap the other hand to its knuckles, the character's couldn't).

This moves each knuckle back along its own first segment by a share of
that segment's length (`EXTEND`), so the segment keeps its direction and
its axes and every other joint stays where it was. The skin between the
new knuckle and the web, which MakeHuman gives to the hand, is shared
out to the fingers again so that it folds at the knuckle (`reweigh`).
The thumb is left alone.

    python knuckles.py            (no Blender needed)
    python knuckles.py --check

It rewrites `HumanParts.glb` (joints, bind matrices, the body's weights),
`HumanoidAnimations.glb` (the skeleton, and the place each take gives
those bones) and the joints `Human.build.json` records, in place, and
marks each file so a second run changes nothing. Run it after `build.py`
and `animations.py` and before `default_model.py`, which refuses a body
without the mark. The garments and the hair name no finger bone in their
weights, so their files are left as they are.
"""

import argparse
import json
import os
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))

PARTS = "HumanParts.glb"
ANIMATIONS = "HumanoidAnimations.glb"
DATA = "Human.build.json"

#: How much longer each first segment becomes, as a share of its length
#: from the web: what brings it to a hand's proportions (a first segment
#: is about 0.21, 0.235, 0.22 and 0.17 of the hand's length; MakeHuman's
#: webs give 0.14, 0.19, 0.16 and 0.12).
EXTEND = {"Index": 0.46, "Middle": 0.26, "Ring": 0.33, "Little": 0.46}
SIDES = ("Left", "Right")
#: The mark a changed file carries (the armature node's `extras`), and
#: its version: raise it when `EXTEND` or `reweigh` change.
MARK, VERSION = "axcenity_knuckles", 1
#: The fold's half width as a share of how far the knuckle moved: the
#: skin goes from the hand's to the finger's across twice this, centred
#: on the knuckle, and is all the finger's at the web.
FOLD = 0.8
#: How far from a finger's line its share of the palm reaches (metres at
#: the default body's size; it follows the hand's).
REACH = 0.030

JSON_CHUNK, BIN_CHUNK = 0x4E4F534A, 0x004E4942
TYPES = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
COUNTS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class File:
    """A glTF binary file whose numbers can be changed where they are."""

    def __init__(self, path):
        self.path = path
        with open(path, "rb") as file:
            data = file.read()
        magic, version, _ = struct.unpack_from("<4sII", data, 0)
        if magic != b"glTF" or version != 2:
            raise ValueError(f"{path} is not a glTF 2 binary file")
        length, kind = struct.unpack_from("<II", data, 12)
        if kind != JSON_CHUNK:
            raise ValueError(f"{path}: the first chunk is not JSON")
        self.json = json.loads(data[20:20 + length])
        at = 20 + length
        length, kind = struct.unpack_from("<II", data, at)
        if kind != BIN_CHUNK:
            raise ValueError(f"{path}: no binary chunk")
        self.bin = bytearray(data[at + 8:at + 8 + length])
        self.names = {node.get("name"): i for i, node in enumerate(self.json["nodes"])}
        self.parent = {c: i for i, node in enumerate(self.json["nodes"]) for c in node.get("children", [])}

    def _place(self, index):
        accessor = self.json["accessors"][index]
        if "sparse" in accessor or "bufferView" not in accessor:
            raise ValueError(f"{self.path}: accessor {index} is sparse")
        view = self.json["bufferViews"][accessor["bufferView"]]
        kind = np.dtype(TYPES[accessor["componentType"]])
        width = COUNTS[accessor["type"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        stride = view.get("byteStride") or kind.itemsize * width
        return accessor, kind, width, start, stride

    def read(self, index):
        """An accessor's numbers, a row an element."""
        accessor, kind, width, start, stride = self._place(index)
        rows = np.ndarray((accessor["count"], width), dtype=kind, buffer=self.bin, offset=start,
                          strides=(stride, kind.itemsize))
        return rows.copy()

    def put(self, index, rows):
        """Writes an accessor's numbers back where they were."""
        accessor, kind, width, start, stride = self._place(index)
        there = np.ndarray((accessor["count"], width), dtype=kind, buffer=self.bin, offset=start,
                           strides=(stride, kind.itemsize))
        there[:] = rows
        if "min" in accessor and "max" in accessor and kind.kind == "f":
            accessor["min"] = [float(v) for v in there.min(axis=0)]
            accessor["max"] = [float(v) for v in there.max(axis=0)]

    def local(self, index):
        node = self.json["nodes"][index]
        if "matrix" in node:
            return np.array(node["matrix"], dtype=float).reshape(4, 4).T
        m = np.eye(4)
        m[:3, :3] = turn(node.get("rotation", (0, 0, 0, 1))) * np.array(node.get("scale", (1, 1, 1)), dtype=float)
        m[:3, 3] = node.get("translation", (0, 0, 0))
        return m

    def world(self, index):
        m = self.local(index)
        while index in self.parent:
            index = self.parent[index]
            m = self.local(index) @ m
        return m

    def write(self, path=None):
        text = json.dumps(self.json, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        body = bytes(self.bin) + b"\0" * (-len(self.bin) % 4)
        with open(path or self.path, "wb") as file:
            file.write(struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(text) + 8 + len(body)))
            file.write(struct.pack("<II", len(text), JSON_CHUNK))
            file.write(text)
            file.write(struct.pack("<II", len(body), BIN_CHUNK))
            file.write(body)


def turn(q):
    """A glTF rotation (x, y, z, w) as a matrix."""
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def fingers():
    return [(side, finger) for side in SIDES for finger in EXTEND]


def marked(model):
    """The version of this change a file carries (0 for none)."""
    root = model.json["nodes"][model.json["skins"][0].get("skeleton", model.json["skins"][0]["joints"][0])]
    marks = [(node.get("extras") or {}).get(MARK, 0) for node in model.json["nodes"]]
    return max(marks + [(root.get("extras") or {}).get(MARK, 0)])


def mark(model):
    """Marks the skeleton's own top node (the armature, where the file has one)."""
    top = model.json["skins"][0]["joints"][0]
    while top in model.parent:
        top = model.parent[top]
    model.json["nodes"][top].setdefault("extras", {})[MARK] = VERSION


class Knuckle:
    """One finger's knuckle in a file, before and after: where it was (the
    web), where it goes, and the line of its first segment (world axes,
    at rest)."""

    def __init__(self, model, side, finger):
        self.bone = f"{side}{finger}Proximal"
        self.next = f"{side}{finger}Intermediate"
        self.hand = f"{side}Hand"
        self.node, self.child = model.names[self.bone], model.names[self.next]
        there = model.world(self.node)
        self.web = there[:3, 3].copy()
        self.pip = model.world(self.child)[:3, 3].copy()
        self.length = float(np.linalg.norm(self.pip - self.web))
        self.along = (self.pip - self.web) / self.length
        self.grow = EXTEND[finger] * self.length
        self.at = self.web - self.grow * self.along
        # The same in the bone's own space, and in its parent's.
        mine = model.local(self.node)
        step = np.array(model.json["nodes"][self.child].get("translation", (0, 0, 0)), dtype=float)
        self.own = step / np.linalg.norm(step)  # the segment's line in the bone's space
        self.in_parent = mine[:3, :3] @ self.own
        self.in_parent /= np.linalg.norm(self.in_parent)
        self.scale = float(np.linalg.norm(step)) / self.length  # the file's units a metre, along the bone


def move_joints(model, knuckles):
    """Moves the knuckles in the file's skeleton and its bind matrices."""
    nodes = model.json["nodes"]
    for k in knuckles:
        node, child = nodes[k.node], nodes[k.child]
        if "matrix" in node or "matrix" in child:
            raise ValueError(f"{model.path}: {k.bone} is given as a matrix")
        grow = k.grow * k.scale
        node["translation"] = [float(v) for v in np.array(node["translation"], dtype=float) - grow * k.in_parent]
        child["translation"] = [float(v) for v in np.array(child["translation"], dtype=float) + grow * k.own]
    for skin in model.json.get("skins", []):
        if "inverseBindMatrices" not in skin:
            continue
        binds = model.read(skin["inverseBindMatrices"]).astype(float)
        for k in knuckles:
            if k.node not in skin["joints"]:
                continue
            row = skin["joints"].index(k.node)
            bind = binds[row].reshape(4, 4).T
            # The bone's new place is its old one moved back along its own
            # line, so its bind matrix is the old one moved forward by it.
            back = np.eye(4)
            back[:3, 3] = k.grow * k.scale * k.own
            binds[row] = (back @ bind).T.reshape(16)
        model.put(skin["inverseBindMatrices"], binds)


def smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3.0 - 2.0 * x)


def shares(points, knuckles):
    """How much of the hand's hold on each point goes to each of one
    hand's fingers ({bone: a share a point}): none behind the fold, all of
    it from the web on, shared between the fingers a point lies between
    by how near their lines it is."""
    near, fold = [], []
    # The reach follows the hand's size: the four first segments of the
    # default body are 122.5 mm together.
    reach = REACH * sum(k.length for k in knuckles) / 0.1225
    for k in knuckles:
        d = points - k.at
        s = d @ k.along
        r = np.linalg.norm(d - s[:, None] * k.along, axis=1)
        near.append(np.clip(1.0 - r / max(reach, 1e-6), 0.0, None))
        half = FOLD * k.grow
        fold.append(smooth((s + half) / (2.0 * half)))
    near, fold = np.array(near), np.array(fold)
    total = near.sum(axis=0)
    # The whole thickness of the palm under a finger goes with it, and
    # the webs between two fingers with both. Past the fingers' reach
    # nothing is taken: the thumb's side stays the hand's.
    within = smooth(near.max(axis=0) / 0.25)
    part = np.where(total > 1e-9, near / np.maximum(total, 1e-9), 0.0)
    return {k.bone: part[i] * within * fold[i] for i, k in enumerate(knuckles)}


def reweigh(points, joints, weights, names, knuckles):
    """New (joints, weights) for a skin's corners: the hand's weight on
    the skin between each new knuckle and its web goes to the fingers
    (`shares`). At most four bones a corner, adding to one. Returns them
    with how many corners changed."""
    count = len(points)
    column = {name: i for i, name in enumerate(names)}
    changed = np.zeros(count, dtype=bool)
    slots = weights.shape[1]
    # Dense over the bones this touches only: the hands and their fingers.
    j, w = joints.astype(np.int64).copy(), weights.astype(float).copy()
    for side in SIDES:
        mine = [k for k in knuckles if k.bone.startswith(side)]
        hand = column.get(f"{side}Hand")
        if hand is None or not mine:
            continue
        held = np.where(j == hand, w, 0.0).sum(axis=1)
        rows = np.nonzero(held > 1e-6)[0]
        if not len(rows):
            continue
        part = shares(points[rows], mine)
        for n, row in enumerate(rows):
            give = {column[bone]: held[row] * share[n] for bone, share in part.items()
                    if bone in column and share[n] > 1e-4}
            if not give:
                continue
            have = {}
            for slot in range(slots):
                if w[row, slot] > 0:
                    have[j[row, slot]] = have.get(j[row, slot], 0.0) + w[row, slot]
            given = sum(give.values())
            have[hand] = have.get(hand, 0.0) - given
            for bone, amount in give.items():
                have[bone] = have.get(bone, 0.0) + amount
            kept = sorted(((amount, bone) for bone, amount in have.items() if amount > 1e-5), reverse=True)[:slots]
            total = sum(amount for amount, _ in kept)
            j[row], w[row] = 0, 0.0
            for slot, (amount, bone) in enumerate(kept):
                j[row, slot], w[row, slot] = bone, amount / total
            changed[row] = True
    return j, w, int(changed.sum())


def reweigh_meshes(model, knuckles):
    """Shares the hand's skin out in every skinned mesh of the file."""
    done, changed = set(), 0
    nodes = model.json["nodes"]
    for index, node in enumerate(nodes):
        if "mesh" not in node or "skin" not in node:
            continue
        names = [nodes[joint].get("name") for joint in model.json["skins"][node["skin"]]["joints"]]
        there = model.world(index)
        for primitive in model.json["meshes"][node["mesh"]]["primitives"]:
            attributes = primitive["attributes"]
            if "JOINTS_0" not in attributes:
                continue
            key = (attributes["JOINTS_0"], attributes["WEIGHTS_0"])
            if key in done:
                continue
            done.add(key)
            if "JOINTS_1" in attributes:
                raise ValueError(f"{model.path}: more than four bones a corner")
            points = model.read(attributes["POSITION"]).astype(float)
            points = points @ there[:3, :3].T + there[:3, 3]
            joints = model.read(attributes["JOINTS_0"])
            raw = model.read(attributes["WEIGHTS_0"])
            whole = {"u1": 255.0, "<u2": 65535.0}.get(TYPES[model.json["accessors"][attributes["WEIGHTS_0"]]["componentType"]])
            weights = raw.astype(float) / whole if whole else raw.astype(float)
            new_joints, new_weights, n = reweigh(points, joints, weights, names, knuckles)
            if not n:
                continue
            changed += n
            model.put(attributes["JOINTS_0"], new_joints.astype(joints.dtype))
            model.put(attributes["WEIGHTS_0"], np.round(new_weights * whole).astype(raw.dtype) if whole
                      else new_weights.astype(raw.dtype))
    return changed


def move_takes(model, knuckles):
    """Gives every take the bones' new places: a take keys each bone's
    place as well as its turn, and would put the knuckles back."""
    by_node = {}
    for k in knuckles:
        by_node[k.node] = ("knuckle", k)
        by_node[k.child] = ("next", k)
    done = {}
    for animation in model.json.get("animations", []):
        for channel in animation["channels"]:
            target = channel["target"]
            if target.get("path") != "translation" or target.get("node") not in by_node:
                continue
            role, k = by_node[target["node"]]
            output = animation["samplers"][channel["sampler"]]["output"]
            what = (role, k.bone.replace("Left", "").replace("Right", ""), tuple(np.round(k.in_parent, 5)) if role == "knuckle" else ())
            if output in done:
                # The exporter may store equal runs once; it must be the same change.
                if done[output] != what:
                    raise ValueError(f"{model.path}: accessor {output} is shared by bones that move differently")
                continue
            done[output] = what
            rows = model.read(output).astype(float)
            grow = k.grow * k.scale
            rows = rows - grow * k.in_parent if role == "knuckle" else rows + grow * k.own
            model.put(output, rows.astype(np.float32))
    return len(done)


def first_segments(path):
    """Each finger's first segment in a file, in metres."""
    model = File(path)
    return {k.bone: k.length for k in (Knuckle(model, side, finger) for side, finger in fingers())}


def change_model(path, check=False, like=None):
    """Does it to one file. Returns what it did, or None if it was done.

    `like` is the first segments of a body that has the change: a file
    whose skeleton already has them (takes baked again by `animations.py`,
    which reads its skeleton from the body's file) is only marked, where
    moving its bones a second time would put the knuckles in the wrist.
    """
    model = File(path)
    if marked(model) >= VERSION:
        return None
    if marked(model):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    knuckles = [Knuckle(model, side, finger) for side, finger in fingers()]
    if like and all(abs(k.length - like[k.bone]) < 1e-4 for k in knuckles):
        if not check:
            mark(model)
            model.write()
        return None
    if check:
        return {"todo": True}
    report = {"moved_mm": {k.bone: round(k.grow * 1000, 2) for k in knuckles},
              "first_segment_mm": {k.bone: [round(k.length * 1000, 2), round((k.length + k.grow) * 1000, 2)]
                                   for k in knuckles},
              "knuckles": {k.bone: [float(v) for v in k.at] for k in knuckles}}
    # The skin first: it is shared out by where the joints were and go.
    report["corners"] = reweigh_meshes(model, knuckles)
    move_joints(model, knuckles)
    report["takes"] = move_takes(model, knuckles)
    mark(model)
    model.write()
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say what is still to do and change nothing")
    args = parser.parse_args()
    todo, like = False, None
    for name in (PARTS, ANIMATIONS):
        path = os.path.join(args.folder, name)
        report = change_model(path, check=args.check, like=like)
        if name == PARTS and (report is None or not args.check):
            like = first_segments(path)
        if report is None:
            print(f"knuckles: {name} already has its knuckles")
            continue
        if args.check:
            todo = True
            print(f"knuckles: {name} still has its knuckles at the webs")
            continue
        print(f"knuckles: {name}: {report['corners']} corners shared out again, {report['takes']} key runs moved")
        if name == PARTS:
            for bone, (was, now) in sorted(report["first_segment_mm"].items()):
                print(f"  {bone}: first segment {was} mm, now {now} mm")
            data_path = os.path.join(args.folder, DATA)
            with open(data_path) as file:
                data = json.load(file)
            for bone, at in report["knuckles"].items():
                data["joints"][bone] = [round(v, 5) for v in at]
            data["knuckles"] = {"version": VERSION, "extend": EXTEND, "moved_mm": report["moved_mm"]}
            with open(data_path, "w") as file:
                json.dump(data, file, indent=1)
    if args.check and todo:
        sys.exit(1)


if __name__ == "__main__":
    main()
