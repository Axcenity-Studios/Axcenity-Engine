"""Adds a natural jump to the starter takes: `JumpNatural`, `FallNatural`
and `LandNatural`.

The library's jump is a cartoon's (Paul, 2026-12-25: "playful and
exaggerated"): it starts in a squat with the knees at 70 degrees, tucks
the feet half a metre up under the body with the arms raised past the
shoulders (64 to 106 degrees from hanging), holds the arms out and one
knee up all the way down (`Fall`), and lands in a squat that takes the
hips down by half their height and bends the back 50 degrees (`Land`).
A person hopping half a metre bends the knees to about 120 degrees to
push off, swings the arms forward to about the chest, keeps the legs
nearly straight in the air and soaks up the landing with a quarter
squat that is over in about half a second.

Each new take is the library's, every key turned part of the way from
the standing Idle's first pose (`CALM`) toward the library's pose, by a
share for each part of the body (`KEEP`): the arms keep a third of their
swing, the legs and back a little under half, the fingers, eyes and jaw
all of theirs. So the timing and the weight shifts are the mocap's own,
only smaller. Then:

- `JumpNatural` starts at the push off the ground, not in the squat
  before it (the controller leaves the ground as Jump is pressed), and
  plays the library's rise and tuck in `JUMP_SECONDS`, about the time a
  half-metre hop rises and turns to fall, ending on `FallNatural`'s first
  pose so the two run on.
- `FallNatural` is `Fall`, toned down the same way, looping.
- `LandNatural` is `Land` played 1.6 times as fast, cut where it stands
  again, and toned down further (`LAND_KEEP`); at each key from the touch down on, the hips are moved down or
  up so the lower foot is on the ground where the Idle's are, so the
  smaller squat doesn't float the feet or sink them.

The library's own takes stay as they are (the state machine plays them as
`JumpPlayful`, `FallPlayful` and `LandHard`).

    python jump_natural.py            (no Blender needed)
    python jump_natural.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_natural_jump` on the armature) so a second run changes
nothing. Run it after `animations.py`, `knuckles.py`, `posture.py` and
`head_level.py`, then copy the file into the sample projects as
`animations.py` says (tests `the_natural_jump_is_smaller_than_the_librarys_and_lands_on_its_feet`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from posture import matrix_quat, quat_matrix  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_natural_jump", 1
#: The pose each take is calmed toward: the Idle's first.
CALM = ("Idle", 0.0)
#: Keys a second the new takes are written at (the library's own rate).
RATE = 30.0
#: Seconds `JumpNatural` lasts: a 0.55 m hop under the Natural preset's
#: gravity rises for a quarter second and is down again in half a second.
JUMP_SECONDS = 0.5
#: Where in the library's `Jump` the push off the ground is under way
#: (it starts in the squat before it: the hips at 0.52 m, standing at 0.17 s).
JUMP_FROM = 0.1
#: How much faster `LandNatural` plays than `Land`, and where in `Land` it
#: ends (standing again; the rest is the Idle): a hop's landing is soaked
#: up and over in about half a second.
LAND_SPEED, LAND_UNTIL = 1.6, 0.9
#: Where in `Land` the feet are on the ground (before it they reach for it).
TOUCH_DOWN = 0.1
#: The landing keeps this much of what the rest keep (`KEEP`): the
#: library's squats the hips down by half their height and bends the back
#: 50 degrees, where a hop's bends the knees to about 135 and the back
#: hardly at all.
LAND_KEEP = 0.65
#: (new take, library take, from, until, seconds or None for its own
#: length, share of `KEEP`)
TAKES = (
    ("JumpNatural", "Jump", JUMP_FROM, None, JUMP_SECONDS, 1.0),
    ("FallNatural", "Fall", 0.0, None, None, 1.0),
    ("LandNatural", "Land", 0.0, LAND_UNTIL, LAND_UNTIL / LAND_SPEED, LAND_KEEP),
)
#: Share of the library's movement away from the calm pose each part
#: keeps, by the start of its bones' names; the first match wins.
KEEP = (
    (("Left", "Right"), ("Thumb", "Index", "Middle", "Ring", "Little"), 1.0),
    (("Left", "Right"), ("Shoulder",), 0.4),
    (("Left", "Right"), ("UpperArm", "LowerArm", "Hand"), 0.35),
    (("Left", "Right"), ("UpperLeg", "LowerLeg", "Foot", "Toes"), 0.45),
    (("",), ("Hips", "Spine", "Chest", "UpperChest", "Neck", "Head"), 0.5),
)
#: What the hips' place keeps of its rise and fall away from the calm.
KEEP_HIPS_PLACE = 0.45


def keep_for(name):
    for sides, parts, share in KEEP:
        for side in sides:
            if name.startswith(side) and name[len(side):] in [p + t for p in parts for t in ("", "Twist")]:
                return share
    return 1.0


class Take:
    """One take's channels, read at any time between its keys."""

    def __init__(self, model, name):
        self.model = model
        found = [a for a in model.json["animations"] if a["name"] == name]
        if not found:
            raise ValueError(f"{ANIMATIONS} has no take {name}")
        self.animation = found[0]
        self.channels = {}
        for channel in self.animation["channels"]:
            sampler = self.animation["samplers"][channel["sampler"]]
            key = (channel["target"]["node"], channel["target"]["path"])
            self.channels[key] = (model.read(sampler["input"])[:, 0].astype(float),
                                  model.read(sampler["output"]).astype(float), sampler["interpolation"])
        self.duration = max(times[-1] for times, _, _ in self.channels.values())

    def at(self, node, path, t):
        if (node, path) not in self.channels:
            rest = {"rotation": (0, 0, 0, 1), "translation": (0, 0, 0), "scale": (1, 1, 1)}[path]
            return np.array(self.model.json["nodes"][node].get(path, rest), dtype=float)
        times, values, how = self.channels[(node, path)]
        if t <= times[0]:
            return values[0].copy()
        if t >= times[-1]:
            return values[-1].copy()
        i = int(np.searchsorted(times, t, side="right")) - 1
        if how == "STEP":
            return values[i].copy()
        f = (t - times[i]) / (times[i + 1] - times[i])
        a, b = values[i], values[i + 1]
        if path == "rotation":
            return slerp(a, b, f)
        return a * (1 - f) + b * f


def slerp(a, b, f):
    a, b = np.asarray(a, float), np.asarray(b, float)
    if np.dot(a, b) < 0:
        b = -b
    d = np.clip(np.dot(a, b), -1.0, 1.0)
    if d > 0.9995:
        q = a + (b - a) * f
    else:
        angle = np.arccos(d)
        q = (np.sin((1 - f) * angle) * a + np.sin(f * angle) * b) / np.sin(angle)
    return q / np.linalg.norm(q)


def world_places(model, turns, places):
    """Each node's place in the file's space from its local turn and place."""
    out = {}

    def place(i):
        if i in out:
            return out[i]
        local = np.eye(4)
        local[:3, :3] = quat_matrix(turns[i])
        local[:3, 3] = places[i]
        out[i] = out_of(model, i, place) @ local
        return out[i]

    for i in turns:
        place(i)
    return out


def out_of(model, i, place):
    return place(model.parent[i]) if i in model.parent else np.eye(4)


def build(model, name, source, start, until, seconds, scale):
    """The new take's keys: {(node, path): (times, values)}."""
    take = Take(model, source)
    calm = Take(model, CALM[0])
    until = take.duration if until is None else until
    seconds = (until - start) if seconds is None else seconds
    count = max(2, int(round(seconds * RATE)) + 1)
    times = np.linspace(0.0, seconds, count)
    sources = start + (until - start) * times / seconds
    nodes = model.json["nodes"]
    channels = {}
    turned = [i for (i, path) in take.channels if path == "rotation"]
    for i in turned:
        share = keep_for(nodes[i].get("name", ""))
        share = share if share >= 1.0 else share * scale
        rest = calm.at(i, "rotation", CALM[1])
        channels[(i, "rotation")] = np.array([slerp(rest, take.at(i, "rotation", t), share) for t in sources])
    hips = model.names["Hips"]
    for (i, path) in take.channels:
        if path == "rotation":
            continue
        values = np.array([take.at(i, path, t) for t in sources])
        if i == hips and path == "translation":
            rest = calm.at(i, path, CALM[1])
            values = rest + (values - rest) * KEEP_HIPS_PLACE * scale
        channels[(i, path)] = values
    if source == "Land":
        on_the_ground(model, calm, channels, sources)
    return times, channels


def on_the_ground(model, calm, channels, sources):
    """From the touch down, moves the hips so the lower foot stands where
    the Idle's do."""
    nodes = model.json["nodes"]
    every = range(len(nodes))
    feet = [model.names["LeftFoot"], model.names["RightFoot"]]
    hips = model.names["Hips"]

    def pose(key):
        turns = {i: channels[(i, "rotation")][key] if (i, "rotation") in channels else calm.at(i, "rotation", 0.0)
                 for i in every}
        places = {i: channels[(i, "translation")][key] if (i, "translation") in channels
                  else calm.at(i, "translation", 0.0) for i in every}
        return world_places(model, turns, places)

    calm_pose = world_places(model, {i: calm.at(i, "rotation", CALM[1]) for i in every},
                             {i: calm.at(i, "translation", CALM[1]) for i in every})
    ground = min(calm_pose[f][1, 3] for f in feet)
    for key, t in enumerate(sources):
        if t < TOUCH_DOWN:
            continue
        placed = pose(key)
        low = min(placed[f][1, 3] for f in feet)
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        channels[(hips, "translation")][key] += above.T @ np.array([0.0, ground - low, 0.0])


def append(model, rows, kind="f4", limits=False):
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


def add(model, name, times, channels):
    keys = append(model, times.reshape(-1, 1), limits=True)
    samplers, out = [], []
    for (node, path), values in channels.items():
        samplers.append({"input": keys, "output": append(model, values), "interpolation": "LINEAR"})
        out.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
    model.json["animations"].append({"name": name, "channels": out, "samplers": samplers})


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
        print(f"jump_natural: {ANIMATIONS} already has the natural jump")
        return
    if args.check:
        print(f"jump_natural: {ANIMATIONS} has only the library's jump")
        sys.exit(1)
    if marked(model) or any(a["name"] in [t[0] for t in TAKES] for a in model.json["animations"]):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    for name, source, start, until, seconds, scale in TAKES:
        times, channels = build(model, name, source, start, until, seconds, scale)
        add(model, name, times, channels)
        print(f"jump_natural: {name} from {source}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
