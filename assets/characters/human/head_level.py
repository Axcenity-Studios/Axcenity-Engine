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
go with the head.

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
MARK, VERSION = "axcenity_head_level", 1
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
    mark(model)
    model.write()
    print(f"head_level: raised the head {RAISE:g} degrees in {len(done)} key runs")


if __name__ == "__main__":
    main()
