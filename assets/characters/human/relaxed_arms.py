"""Relaxes the starter walks' arms and hands: elbows closer to the body
and the fingers loose instead of in fists.

The library's walk holds its upper arms 17 degrees out from the body and
its jog 45, and every standing take (`Idle`, the walk, the jog) holds both
hands in tight fists, so at a walk the character carried its arms wide
with clenched fists (2026-12-26, movement stage 4b). A person walking at
ease lets the arms hang close to the body with the fingers half open, a
little more bent toward the little finger.

- The upper arm keys of `Walk`, `Run` (the jog) and their backward takes
  turn the arm in toward the body, about the line the body faces, by a
  share of how far out it hangs (`KEEP` of it stays) but never so far that
  the wrist comes nearer the hips' middle than `HAND_OUT`, so each arm
  still swings as the mocap swung it and the hand passes the thigh.
- The finger and thumb keys of those takes, the `Idle` and the natural
  jump's take the library's own relaxed hand, from its `CrouchWalk`. The
  `Sprint` keeps its fists, so a hand closes as a run builds to a sprint.

    python relaxed_arms.py            (no Blender needed)
    python relaxed_arms.py --check

It writes new keys into `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_relaxed_arms` on the armature) so a second run changes
nothing. Run it after `walk_back.py`, then copy the file into the sample
projects as `animations.py` says (test
`the_walks_hang_the_arms_close_with_the_hands_open`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from posture import about, matrix_quat, quat_matrix  # noqa: E402
from walk_back import append  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK = "axcenity_relaxed_arms"
VERSION = 1
#: How much of an upper arm's angle out from the body stays.
KEEP = 0.6
#: The closest a wrist comes in toward the middle of the hips, in metres
#: across the body, so a hand passing the thigh doesn't brush it (the
#: hips' joints are 0.11 m out, the thigh's outside about 0.19).
HAND_OUT = 0.23
#: The takes whose arms come in.
ARMS = ("Walk", "Run", "StrollBack", "JogBack")
#: The takes whose hands open, and the take whose hand they take.
HANDS = ARMS + ("Idle", "JumpNatural", "FallNatural", "LandNatural")
RELAXED = "CrouchWalk"
FINGERS = ("Thumb", "Index", "Middle", "Ring", "Little")
UP = np.array([0.0, 1.0, 0.0])


def take(model, name):
    found = [a for a in model.json["animations"] if a["name"] == name]
    if not found:
        raise ValueError(f"{ANIMATIONS} has no take {name}")
    return found[0]


def sampled(model, animation):
    """Each (node, path)'s key times and values in `animation`."""
    keys = {}
    for channel in animation["channels"]:
        sampler = animation["samplers"][channel["sampler"]]
        target = channel["target"]
        keys[(target["node"], target["path"])] = (
            model.read(sampler["input"])[:, 0].astype(float),
            model.read(sampler["output"]).astype(float),
        )
    return keys


def value(model, keys, node, path, t):
    rest = {"rotation": (0, 0, 0, 1), "translation": (0, 0, 0), "scale": (1, 1, 1)}[path]
    if (node, path) not in keys:
        return np.array(model.json["nodes"][node].get(path, rest), dtype=float)
    times, values = keys[(node, path)]
    if t <= times[0]:
        return values[0]
    if t >= times[-1]:
        return values[-1]
    i = int(np.searchsorted(times, t)) - 1
    f = (t - times[i]) / (times[i + 1] - times[i])
    a, b = values[i], values[i + 1]
    if path == "rotation":
        b = -b if a.dot(b) < 0 else b
        q = a * (1 - f) + b * f
        return q / np.linalg.norm(q)
    return a * (1 - f) + b * f


def world(model, keys, node, t, out):
    """The node's world matrix at time `t`, remembered in `out`."""
    if node not in out:
        local = np.eye(4)
        local[:3, :3] = quat_matrix(value(model, keys, node, "rotation", t)) * value(model, keys, node, "scale", t)
        local[:3, 3] = value(model, keys, node, "translation", t)
        parent = model.parent.get(node)
        out[node] = local if parent is None else world(model, keys, parent, t, out) @ local
    return out[node]


def turning(m):
    """A world matrix's turn, without its scale."""
    turn = m[:3, :3]
    return turn / np.linalg.norm(turn, axis=0)


def channel(animation, node, path):
    for c in animation["channels"]:
        if c["target"]["node"] == node and c["target"]["path"] == path:
            return c
    return None


def replace(model, animation, found, values):
    """Points `found`'s sampler at new value keys (accessors are shared)."""
    sampler = animation["samplers"][found["sampler"]]
    sampler["output"] = append(model, np.asarray(values, dtype=np.float32))


def bring_in(model, name):
    """Turns `name`'s upper arm keys in toward the body; returns the most
    an arm came in, in degrees."""
    animation = take(model, name)
    keys = sampled(model, animation)
    most = 0.0
    for side, other in (("Left", "Right"), ("Right", "Left")):
        arm, below = model.names[side + "UpperArm"], model.names[side + "LowerArm"]
        found = channel(animation, arm, "rotation")
        if found is None:
            raise ValueError(f"{name} has no {side}UpperArm keys")
        times, values = keys[(arm, "rotation")]
        turned = []
        for t, q in zip(times, values):
            out = {}
            here = world(model, keys, arm, t, out)
            elbow = world(model, keys, below, t, out)[:3, 3] - here[:3, 3]
            elbow /= np.linalg.norm(elbow)
            across = here[:3, 3] - world(model, keys, model.names[other + "UpperArm"], t, out)[:3, 3]
            across -= UP * across.dot(UP)
            across /= np.linalg.norm(across)
            wide = np.arctan2(elbow.dot(across), -elbow.dot(UP))
            ahead = np.cross(across, UP)
            # Whichever way about `ahead` takes the elbow in.
            way = min((1.0, -1.0), key=lambda s: (about(ahead, s * 0.1) @ elbow).dot(across))
            middle = (world(model, keys, model.names["LeftUpperLeg"], t, out)[:3, 3]
                      + world(model, keys, model.names["RightUpperLeg"], t, out)[:3, 3]) / 2
            wrist = world(model, keys, model.names[side + "Hand"], t, out)[:3, 3] - here[:3, 3]
            angle = max(wide, 0.0) * (1.0 - KEEP)
            # Back off, half a degree at a time, while the wrist comes too near.
            while angle > 0 and (here[:3, 3] + about(ahead, way * angle) @ wrist - middle).dot(across) < HAND_OUT:
                angle = max(angle - np.radians(0.5), 0.0)
            turn = about(ahead, way * angle)
            parent = turning(world(model, keys, model.parent[arm], t, out))
            local = parent.T @ turn @ parent @ quat_matrix(q)
            new = matrix_quat(local)
            turned.append(new if new.dot(q) >= 0 else -new)
            most = max(most, np.degrees(angle))
        replace(model, animation, found, turned)
    return most


def open_hands(model, name, relaxed):
    """Gives `name`'s fingers and thumbs `relaxed`'s constant hand."""
    animation = take(model, name)
    keys = sampled(model, animation)
    changed = 0
    for node, path in list(keys):
        bone = model.json["nodes"][node].get("name", "")
        if path != "rotation" or not any(bone[len(side):].startswith(f) for side in ("Left", "Right") for f in FINGERS if bone.startswith(side)):
            continue
        if (node, path) not in relaxed:
            raise ValueError(f"{RELAXED} has no {bone} keys")
        hand = relaxed[(node, path)][1]
        if np.abs(hand - hand[0]).max() > 1e-4:
            raise ValueError(f"{RELAXED}'s {bone} moves: pick a held hand")
        count = len(keys[(node, path)][1])
        replace(model, animation, channel(animation, node, path), np.repeat(hand[:1], count, axis=0))
        changed += 1
    return changed


def marked(model):
    return max((node.get("extras") or {}).get(MARK, 0) for node in model.json["nodes"])


def mark(model):
    top = model.json["skins"][0]["joints"][0] if model.json.get("skins") else model.names["Root"]
    while top in model.parent:
        top = model.parent[top]
    model.json["nodes"][top].setdefault("extras", {})[MARK] = VERSION


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    path = os.path.join(args.folder, ANIMATIONS)
    model = File(path)
    if marked(model) >= VERSION:
        print(f"relaxed_arms: {ANIMATIONS} already relaxes its arms")
        return
    if args.check:
        print(f"relaxed_arms: {ANIMATIONS} still walks with its arms out and fists closed")
        sys.exit(1)
    if marked(model):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    for name in ARMS:
        print(f"relaxed_arms: {name}'s arms in by up to {bring_in(model, name):.1f} degrees")
    relaxed = sampled(model, take(model, RELAXED))
    for name in HANDS:
        print(f"relaxed_arms: {name}'s hands open ({open_hands(model, name, relaxed)} finger bones)")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
