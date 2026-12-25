"""Straightens the upper back of the starter takes a character moves in.

The library's jog (our `Run`) bends the chest and the top of the back
forward by 35 to 45 degrees more than the body stands (`Sprint` 30,
`Walk` and `Idle` about 20), so a running character's shoulders curled
over, the skin bulged between the shoulder blades and a shirt over it
showed a hump (Paul, 2026-12-24, playing in third person behind the
character). A runner's back keeps about its standing curve: the lean
comes from the hips, about 15 degrees from vertical between the low back
and the base of the neck at an easy run (https://pmc.ncbi.nlm.nih.gov/articles/PMC11093285).

For each take it lists (`TAKES`), at each key it measures how far each of
the two upper back joints (`JOINTS`, the chest and the upper chest) bends
forward more than at rest, in the body's own up-and-forward plane, and
keeps at most about `KEEP` degrees of that (a smooth limit, so a bend
under it is kept nearly as it was): the rest is turned back about that
joint. The bones the upper chest carries (`HELD`: the neck and the
collarbones) keep the turn they had in the world, so the head looks
where it did and the arms swing as they did, from shoulders that sit
further back. Nothing else changes: the legs, the hips and the low back
are as the take has them.

    python posture.py            (no Blender needed)
    python posture.py --check

It rewrites `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_posture` on the armature) so a second run changes
nothing. Run it after `animations.py` and `knuckles.py`, then copy the file
into the sample projects as `animations.py` says.
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
TAKES = ("Run", "Sprint")
ROOT_MOTION = "_RootMotion"
#: Each joint, the bone it bends toward (whose head ends its segment).
JOINTS = (("Chest", "UpperChest"), ("UpperChest", "Neck"))
HELD = ("Neck", "LeftShoulder", "RightShoulder")
#: Degrees of forward bend past rest a joint keeps at most.
KEEP = 10.0
MARK, VERSION = "axcenity_posture", 1
#: The body's way across (left) at rest, in the file's space: it faces +Z.
ACROSS = np.array([1.0, 0.0, 0.0])


def quat_matrix(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def matrix_quat(m):
    """A rotation matrix as a glTF rotation (x, y, z, w)."""
    t = np.trace(m)
    if t > 0:
        s = 2 * np.sqrt(t + 1)
        q = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, s / 4]
    else:
        i = int(np.argmax(np.diag(m)))
        j, k = (i + 1) % 3, (i + 2) % 3
        s = 2 * np.sqrt(1 + m[i, i] - m[j, j] - m[k, k])
        q = [0.0, 0.0, 0.0, (m[k, j] - m[j, k]) / s]
        q[i] = s / 4
        q[j] = (m[j, i] + m[i, j]) / s
        q[k] = (m[k, i] + m[i, k]) / s
    q = np.array(q)
    return q / np.linalg.norm(q)


def about(axis, angle):
    """A turn by `angle` radians about the unit `axis`."""
    x, y, z = axis
    c, s = np.cos(angle), np.sin(angle)
    return np.array([[c + x * x * (1 - c), x * y * (1 - c) - z * s, x * z * (1 - c) + y * s],
                     [y * x * (1 - c) + z * s, c + y * y * (1 - c), y * z * (1 - c) - x * s],
                     [z * x * (1 - c) - y * s, z * y * (1 - c) + x * s, c + z * z * (1 - c)]])


def bend(axis, before, after):
    """How far, in degrees, `after` turns forward from `before` about `axis`."""
    before = before - axis * before.dot(axis)
    after = after - axis * after.dot(axis)
    return np.degrees(np.arctan2(axis.dot(np.cross(before, after)), before.dot(after)))


def kept(extra):
    """How much of a forward bend `extra` degrees past rest stays."""
    return extra if extra <= 0 else KEEP * np.tanh(extra / KEEP)


class Take:
    """One take's keys for the bones from the root to the upper chest's."""

    def __init__(self, model, animation):
        self.model, self.animation = model, animation
        self.channels = {}
        for channel in animation["channels"]:
            target = channel["target"]
            self.channels[(target["node"], target["path"])] = animation["samplers"][channel["sampler"]]
        rotation = self.channels[(model.names["UpperChest"], "rotation")]
        self.times = model.read(rotation["input"])[:, 0]

    def keys(self, node, path):
        """The node's `path` at each of the upper chest's keys."""
        nodes = self.model.json["nodes"]
        default = {"rotation": (0, 0, 0, 1), "translation": (0, 0, 0)}[path]
        sampler = self.channels.get((node, path))
        if sampler is None:
            return np.tile(np.array(nodes[node].get(path, default), dtype=float), (len(self.times), 1))
        times = self.model.read(sampler["input"])[:, 0]
        values = self.model.read(sampler["output"]).astype(float)
        if len(times) == len(self.times) and np.allclose(times, self.times):
            return values
        # A bone that doesn't move keys its one place twice; one keyed at
        # other times is read between its keys.
        if np.allclose(values, values[0]):
            return np.tile(values[0], (len(self.times), 1))
        out = np.stack([np.interp(self.times, times, values[:, k]) for k in range(values.shape[1])], axis=1)
        if path == "rotation":
            out /= np.linalg.norm(out, axis=1, keepdims=True)
        return out


def straighten(model, animation):
    """Does it to one take. Returns the most it turned a joint back, degrees."""
    nodes = model.json["nodes"]
    take = Take(model, animation)
    chain = []
    index = model.names["UpperChest"]
    while True:
        chain.insert(0, index)
        if index not in model.parent:
            break
        index = model.parent[index]
    held = [model.names[name] for name in HELD]
    # The bones between the upper chest and those it holds, parents first.
    between = []
    for i in held:
        above = []
        index = model.parent[i]
        while index not in chain:
            above.insert(0, index)
            index = model.parent[index]
        between += [b for b in above if b not in between]
    bones = chain + between + held
    count = len(take.times)
    turns = {i: np.array([quat_matrix(q) for q in take.keys(i, "rotation")]) for i in bones}
    places = {i: take.keys(i, "translation") for i in bones}

    def rest(i):
        return quat_matrix(nodes[i].get("rotation", (0, 0, 0, 1))), np.array(nodes[i].get("translation", (0, 0, 0)), float)

    def world(key, rests=False):
        """Each bone's (turn, place) in the file's space at a key."""
        out = {}
        for i in bones:
            turn, place = rest(i) if rests else (turns[i][key], places[i][key])
            parent = model.parent.get(i)
            if parent in out:
                above, at = out[parent]
                out[i] = (above @ turn, at + above @ place)
            else:
                out[i] = (turn, place)
        return out

    standing = world(0, rests=True)
    joints = [(model.names[a], model.names[b]) for a, b in JOINTS]

    def bent(poses):
        out = []
        for joint, toward in joints:
            parent = model.parent[joint]
            axis = poses[joint][0] @ standing[joint][0].T @ ACROSS
            axis /= np.linalg.norm(axis)
            out.append((axis, bend(axis, poses[joint][1] - poses[parent][1], poses[toward][1] - poses[joint][1])))
        return out

    at_rest = [b for _, b in bent(standing)]
    most = 0.0
    for key in range(count):
        held_world = {i: world(key)[i][0] for i in held}
        for k, ((joint, _), rested) in enumerate(zip(joints, at_rest)):
            poses = world(key)
            parent = model.parent[joint]
            axis, now = bent(poses)[k]
            back = (now - rested) - kept(now - rested)
            if back <= 1e-4:
                continue
            most = max(most, back)
            above = poses[parent][0]
            turn = about(axis, -np.radians(back))
            turns[joint][key] = above.T @ turn @ above @ turns[joint][key]
        poses = world(key)
        for i in held:
            turns[i][key] = poses[model.parent[i]][0].T @ held_world[i]
    for i in [model.names[a] for a, _ in JOINTS] + held:
        sampler = take.channels.get((i, "rotation"))
        if sampler is None or sampler["interpolation"] == "STEP":
            raise ValueError(f"{animation['name']}: {nodes[i]['name']} has no keys of its own to change")
        model.put(sampler["output"], np.array([matrix_quat(m) for m in turns[i]], dtype=np.float32))
    return most


def marked(model):
    return max((node.get("extras") or {}).get(MARK, 0) for node in model.json["nodes"])


def mark(model):
    top = model.json["skins"][0]["joints"][0] if model.json.get("skins") else model.names["Root"]
    while top in model.parent:
        top = model.parent[top]
    model.json["nodes"][top].setdefault("extras", {})[MARK] = VERSION


def shared(model, names):
    """Raises if a rotation run this changes is used by another take."""
    uses = {}
    for animation in model.json["animations"]:
        for sampler in animation["samplers"]:
            uses.setdefault(sampler["output"], []).append(animation["name"])
    for animation in model.json["animations"]:
        if animation["name"] not in names:
            continue
        for channel in animation["channels"]:
            target = channel["target"]
            output = animation["samplers"][channel["sampler"]]["output"]
            bone = model.json["nodes"][target["node"]].get("name")
            others = [name for name in uses[output] if name not in names]
            if target["path"] == "rotation" and bone in [a for a, _ in JOINTS] + list(HELD) and others:
                raise ValueError(f"{animation['name']}: {bone}'s keys are shared with {others}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    path = os.path.join(args.folder, ANIMATIONS)
    model = File(path)
    if marked(model) >= VERSION:
        print(f"posture: {ANIMATIONS} already has its takes' backs straightened")
        return
    if args.check:
        print(f"posture: {ANIMATIONS} still has its takes' backs as the library bends them")
        sys.exit(1)
    if marked(model):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    # A take's copy with root motion plays the same keys.
    names = [a["name"] for a in model.json["animations"] if a["name"].removesuffix(ROOT_MOTION) in TAKES]
    shared(model, names)
    done = set()
    for animation in model.json["animations"]:
        if animation["name"] not in names:
            continue
        changed = [model.names[name] for name in [a for a, _ in JOINTS] + list(HELD)]
        outputs = {animation["samplers"][c["sampler"]]["output"] for c in animation["channels"]
                   if c["target"]["path"] == "rotation" and c["target"]["node"] in changed}
        if outputs <= done:
            print(f"posture: {animation['name']}: plays keys already straightened")
            continue
        most = straighten(model, animation)
        done |= outputs
        print(f"posture: {animation['name']}: turned back by at most {most:.1f} degrees")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
