"""Adds walking backward to the starter takes: `StrollBack`, `JogBack` and
`CrouchWalkBack`.

The library has no backward walk since its keyed `WalkBackward` went on
2026-11-25, so a character backing away played its walk forward while it
went back, its feet sliding (Paul, 2026-12-25: fluid movement). A person
walking backward reaches back with a foot, puts the toes down first and
rolls onto the heel, which is nearly a forward walk played in reverse:
each new take is the library's played backward, every key at the time
mirrored from the take's end (`Walk` for `StrollBack`, the jog `Run` for
`JogBack`, `CrouchWalk` for `CrouchWalkBack`), root motion and all. Each
loops as its source does and starts on the same foot, so a blend tree
mixes them in step.

The state machine plays them as `WalkBack` (a blend tree by `Speed`, like
`Walk`) and `CrouchWalkBack`, which turn the hips toward the way the
character goes (`heading: "back"`, `crates/anim/src/heading_turn.rs`).

    python walk_back.py            (no Blender needed)
    python walk_back.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_walk_back` on the armature) so a second run changes
nothing. Run it after `jump_natural.py`, then copy the file into the
sample projects as `animations.py` says (test
`the_backward_walks_are_the_librarys_played_backward`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK = "axcenity_walk_back"
VERSION = 1
# (new take, the take it plays backward)
TAKES = (
    ("StrollBack", "Walk"),
    ("JogBack", "Run"),
    ("CrouchWalkBack", "CrouchWalk"),
)


def append(model, rows, limits=False):
    """Writes rows into the binary chunk; returns their accessor."""
    rows = np.ascontiguousarray(rows, dtype=np.float32)
    while len(model.bin) % 4:
        model.bin.append(0)
    offset = len(model.bin)
    model.bin += rows.tobytes()
    json = model.json
    json["bufferViews"].append({"buffer": 0, "byteOffset": offset, "byteLength": rows.nbytes})
    width = rows.shape[1] if rows.ndim == 2 else 1
    accessor = {"bufferView": len(json["bufferViews"]) - 1, "componentType": 5126, "count": len(rows),
                "type": {1: "SCALAR", 3: "VEC3", 4: "VEC4"}[width]}
    if limits:
        flat = rows.reshape(len(rows), -1)
        accessor["min"] = [float(v) for v in flat.min(axis=0)]
        accessor["max"] = [float(v) for v in flat.max(axis=0)]
    json["accessors"].append(accessor)
    json["buffers"][0]["byteLength"] = len(model.bin)
    return len(json["accessors"]) - 1


def backward(model, name, source):
    """Adds `name`: take `source` played from its end to its start."""
    found = [a for a in model.json["animations"] if a["name"] == source]
    if not found:
        raise ValueError(f"{ANIMATIONS} has no take {source}")
    animation = found[0]
    inputs = {s["input"] for s in animation["samplers"]}
    duration = max(float(model.read(i)[:, 0].max()) for i in inputs)
    samplers, channels = [], []
    for channel in animation["channels"]:
        sampler = animation["samplers"][channel["sampler"]]
        if sampler.get("interpolation", "LINEAR") == "CUBICSPLINE":
            raise ValueError(f"{source} has cubic keys: play them backward by hand")
        times = model.read(sampler["input"])[:, 0].astype(float)
        values = model.read(sampler["output"])
        keys = append(model, (duration - times[::-1]).reshape(-1, 1), limits=True)
        samplers.append({"input": keys, "output": append(model, values[::-1]),
                         "interpolation": sampler.get("interpolation", "LINEAR")})
        channels.append({"sampler": len(samplers) - 1, "target": dict(channel["target"])})
    model.json["animations"].append({"name": name, "channels": channels, "samplers": samplers})
    return duration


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
        print(f"walk_back: {ANIMATIONS} already walks backward")
        return
    if args.check:
        print(f"walk_back: {ANIMATIONS} has no backward walk")
        sys.exit(1)
    if marked(model) or any(a["name"] in [t[0] for t in TAKES] for a in model.json["animations"]):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    for name, source in TAKES:
        seconds = backward(model, name, source)
        print(f"walk_back: {name} is {source} backward, {seconds:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
