"""Raises the head of every starter take to where a person holds it.

The library's head rests tipped back against ours, so `mocap.py`, which
gives each of our bones the turn its counterpart makes from its own rest,
turned our head 9 to 21 degrees down in every take (the Idle 10 to 15,
the Walk 13 to 17): standing at ease, a character looked at the floor in
front of it, tired, its eyes up under its lids (Paul, 2026-12-24, "super
tired or drunk"). Each Head key is turned up by `RAISE` degrees about the
line through the ears, in the world, before the take's own turn (as
`mocap.py`'s `ALIGNED` lines up the limbs' rests), so the Idle holds the
head level to 4 degrees down and every take keeps its own movement. The
neck and everything else are as the take has them; the eyes and the jaw
go with the head. In the standing idles (`CENTRED`) the head also leaned
to one side and turned a little, the same at every key (the Idle 2.9 and
2.6 degrees): that is taken out too, so the eyes are level and the face
looks ahead.

    python head_level.py            (no Blender needed)
    python head_level.py --check

It rewrites `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_head_level` on the armature) so a second run changes
nothing. Run it after `animations.py`, `knuckles.py` and `posture.py`, then
copy the file into the sample projects as `animations.py` says (test
`the_idle_and_walk_hold_the_head_about_level`, `crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from posture import about, matrix_quat, quat_matrix  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
BONE = "Head"
#: Degrees every take's head is raised: the Idle's average was 12.8 down.
RAISE = 11.0
#: The standing idles: the head's tilt to one side and its turn, the
#: same at every key (2.9 and 2.6 degrees in the Idle), are taken out, so
#: the face looks ahead and its eyes are level; its movement stays. The
#: body stands turned as the library made it (13 degrees).
CENTRED = ("Idle", "IdleFoldArms", "IdleLantern", "IdleTorch", "IdleTalking", "IdlePhone", "ShieldIdle")
MARK, VERSION = "axcenity_head_level", 2
#: The body's way across (left) at rest, in the file's space: it faces +Z,
#: so a turn about it by a negative angle lifts the face.
ACROSS = np.array([1.0, 0.0, 0.0])


def rest_world(model, index):
    """The bone's turn in the file's space at rest."""
    nodes = model.json["nodes"]
    chain = []
    while True:
        chain.insert(0, index)
        if index not in model.parent:
            break
        index = model.parent[index]
    turn = np.eye(3)
    for i in chain:
        turn = turn @ quat_matrix(nodes[i].get("rotation", (0, 0, 0, 1)))
    return turn


def chain_of(model, index):
    """The bone and its parents, from the top."""
    chain = []
    while True:
        chain.insert(0, index)
        if index not in model.parent:
            return chain
        index = model.parent[index]


def head_turns(model, animation, head):
    """The head's turn in the file's space at each of its keys in the take."""
    nodes = model.json["nodes"]
    samplers = {}
    for channel in animation["channels"]:
        if channel["target"]["path"] == "rotation":
            samplers[channel["target"]["node"]] = animation["samplers"][channel["sampler"]]
    times = model.read(samplers[head]["input"])[:, 0]

    def keys(i):
        sampler = samplers.get(i)
        if sampler is None:
            return np.tile(np.array(nodes[i].get("rotation", (0, 0, 0, 1)), dtype=float), (len(times), 1))
        at = model.read(sampler["input"])[:, 0]
        values = model.read(sampler["output"]).astype(float)
        if len(at) == len(times) and np.allclose(at, times):
            return values
        out = np.stack([np.interp(times, at, values[:, k]) for k in range(4)], axis=1)
        return out / np.linalg.norm(out, axis=1, keepdims=True)

    rows = [keys(i) for i in chain_of(model, head)]
    turns = []
    for key in range(len(times)):
        turn = np.eye(3)
        for row in rows:
            turn = turn @ quat_matrix(row[key])
        turns.append(turn)
    return turns


def tilt_and_turn(turns, rest):
    """The head's mean tilt to its left (roll) and turn (yaw) from rest, degrees."""
    rolls, yaws = [], []
    for turn in turns:
        moved = turn @ rest.T
        ahead, left = moved @ np.array([0.0, 0.0, 1.0]), moved @ ACROSS
        yaws.append(np.degrees(np.arctan2(ahead[0], ahead[2])))
        rolls.append(np.degrees(np.arcsin(np.clip(left[1], -1, 1))))
    return float(np.mean(rolls)), float(np.mean(yaws))


def mean_turn(turns):
    """The average of turns, as a turn."""
    u, _, vt = np.linalg.svd(np.mean(turns, axis=0))
    return u @ vt


def centre(model, animation, head, rest, output):
    """Takes the head's constant tilt and turn out of one take's keys.
    Returns the (roll, yaw) it took out."""
    taken = np.zeros(2)
    for _ in range(3):
        turns = head_turns(model, animation, head)
        roll, yaw = tilt_and_turn(turns, rest)
        taken += (roll, yaw)
        # The world's turn back, as the head lies on average: each key is
        # turned by it from where that key has the head.
        back = about(np.array([0.0, 1.0, 0.0]), -np.radians(yaw)) @ about(np.array([0.0, 0.0, 1.0]), -np.radians(roll))
        average = mean_turn(turns)
        fix = average.T @ back @ average
        keys = model.read(output).astype(float)
        fixed = np.array([matrix_quat(quat_matrix(q) @ fix) for q in keys])
        fixed[np.sum(fixed * keys, axis=1) < 0] *= -1
        model.put(output, fixed.astype(np.float32))
    return taken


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
        print(f"head_level: {ANIMATIONS} already has its takes' heads raised")
        return
    if args.check:
        print(f"head_level: {ANIMATIONS} still holds its takes' heads down")
        sys.exit(1)
    if marked(model):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    head = model.names[BONE]
    rest = rest_world(model, head)
    # In the head's own axes: the world's lift, as the head lies at rest.
    lift = rest.T @ about(ACROSS, -np.radians(RAISE)) @ rest
    done = set()
    for animation in model.json["animations"]:
        for channel in animation["channels"]:
            target = channel["target"]
            if target["node"] != head or target["path"] != "rotation":
                continue
            output = animation["samplers"][channel["sampler"]]["output"]
            if output in done:
                continue
            keys = model.read(output).astype(float)
            raised = np.array([matrix_quat(quat_matrix(q) @ lift) for q in keys])
            # The same way round as the key it replaces, so nothing flips
            # between keys.
            raised[np.sum(raised * keys, axis=1) < 0] *= -1
            model.put(output, raised.astype(np.float32))
            done.add(output)
    print(f"head_level: raised the head {RAISE:g} degrees in {len(done)} key runs")
    centred = set()
    for animation in model.json["animations"]:
        if animation["name"] not in CENTRED:
            continue
        output = next(animation["samplers"][c["sampler"]]["output"] for c in animation["channels"]
                      if c["target"]["node"] == head and c["target"]["path"] == "rotation")
        if output in centred:
            print(f"head_level: {animation['name']}: plays a head already centred")
            continue
        roll, yaw = centre(model, animation, head, rest, output)
        centred.add(output)
        print(f"head_level: {animation['name']}: took out a tilt of {roll:.1f} and a turn of {yaw:.1f} degrees")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
