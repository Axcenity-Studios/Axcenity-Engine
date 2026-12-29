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
share for each part of the body that changes over the take (its shape:
`jump_shape`, `fall_shape`, `land_shape`); the fingers, eyes and jaw keep
all of theirs. So the timing and the weight shifts are the mocap's own,
only smaller. Then:

- `JumpNatural` starts at the push off the ground, not in the squat
  before it (the controller leaves the ground as Jump is pressed), and
  plays the library's rise in `JUMP_SECONDS`, about the time a half-metre
  hop is in the air. The legs are straight from the push, bend most at the
  top and reach for the ground by the end; the arms swing forward and up
  as it leaves the ground (`swing`, about the line across the body) and
  settle by the top. It ends on `FallNatural`'s first pose, so the two run
  on.
- `FallNatural` is `Fall` with the legs reaching down and the arms carried
  a little forward (`CARRY`; the library holds them behind the body),
  looping.
- `LandNatural` is `Land` played 1.6 times as fast and cut where it stands
  again: the knees give to about 105 degrees a tenth of a second after
  the touch down (the library's squat to 55), the back hardly bends, and
  every part eases to the Idle's pose over its second half, so it stands
  up straight. At each key from the touch down on, the hips are moved
  down or up so the lower foot is on the ground where the Idle's are, and
  the other leg bends to bring its foot down as well (`reach_down`).
  (Coordinator's review of the first version, 2026-12-25: it looked
  lifted, the arms hung still, the landing barely gave and stayed
  hunched.)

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
from posture import about, matrix_quat, quat_matrix  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_natural_jump", 3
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
#: ends (standing again; the rest is the Idle): a hop's landing gives at
#: the knees a tenth of a second after the touch down and is over in about
#: half a second.
LAND_SPEED, LAND_UNTIL = 1.6, 0.9
#: Where in `Land` the feet are on the ground (before it they reach for it).
TOUCH_DOWN = 0.1
#: The parts of the body, by their bones' names (both sides; a part's
#: twist bones go with it).
PARTS = {
    "fingers": ("Thumb", "Index", "Middle", "Ring", "Little"),
    "shoulders": ("Shoulder",),
    "arms": ("UpperArm", "LowerArm", "Hand"),
    "legs": ("UpperLeg", "LowerLeg", "Foot", "Toes"),
    "trunk": ("Hips", "Spine", "Chest", "UpperChest", "Neck", "Head"),
}


def bump(u, top, gone):
    """0 at `u` 0, 1 at `top`, back to 0 at `gone` and after, smoothly."""
    if u <= 0.0 or u >= gone:
        return 0.0
    if u < top:
        return np.sin(0.5 * np.pi * u / top) ** 2
    return np.cos(0.5 * np.pi * (u - top) / (gone - top)) ** 2


def smoothstep(a, b, u):
    x = min(max((u - a) / (b - a), 0.0), 1.0)
    return x * x * (3 - 2 * x)


#: Degrees the arms are carried forward of the library's in the air (it
#: holds them behind the body), easing back to the Idle's on landing.
CARRY = 15.0


#: What each new take keeps of the library's movement away from the calm
#: pose, part by part, at `u` from 0 (its start) to 1 (its end), and how
#: far the arms swing forward (degrees, about the line across the body).
#: The jump: the legs straight from the push, bent most at the top and
#: reaching for the ground again by its end; the arms swing forward and
#: up as it leaves the ground and settle by the top. Its end is the fall's
#: start, so the two run on.
def jump_shape(u):
    return {"shoulders": 0.3, "arms": 0.25, "legs": 0.15 + 0.4 * np.sin(np.pi * u),
            "trunk": 0.45, "hips": 0.45}, CARRY + 38.0 * bump(u, 0.22, 0.75)


#: The fall: the legs reaching down, a little bent, the arms a little out.
def fall_shape(u):
    return {"shoulders": 0.3, "arms": 0.25, "legs": 0.15, "trunk": 0.45, "hips": 0.45}, CARRY


#: The landing: the knees and hips give more than in the air (a quarter
#: squat, not the library's half), the back hardly bends, and everything
#: eases to the Idle's pose over the last part, so it stands up straight.
def land_shape(u):
    fade = 1.0 - smoothstep(0.45, 1.0, u)
    return {"shoulders": 0.3 * fade, "arms": 0.25 * fade, "legs": 0.55 * fade,
            "trunk": 0.18 * fade, "hips": 0.55 * fade}, CARRY * fade


#: (new take, library take, from, until, seconds or None for its own
#: length, its shape)
TAKES = (
    ("JumpNatural", "Jump", JUMP_FROM, None, JUMP_SECONDS, jump_shape),
    ("FallNatural", "Fall", 0.0, None, None, fall_shape),
    ("LandNatural", "Land", 0.0, LAND_UNTIL, LAND_UNTIL / LAND_SPEED, land_shape),
)
#: The bones the forward swing turns: the upper arms, carrying the rest.
SWUNG = ("LeftUpperArm", "RightUpperArm")
#: The body's way across (left) at rest, in the file's space: it faces +Z,
#: so a turn about it by a negative angle swings an arm forward.
ACROSS = np.array([1.0, 0.0, 0.0])


def part_of(name):
    """The part a bone belongs to, or None for one kept as the library has
    it (the root, the eyes and the jaw)."""
    for part, bones in PARTS.items():
        for side in ("Left", "Right", ""):
            if name.startswith(side) and name[len(side):] in [b + t for b in bones for t in ("", "Twist")]:
                return part
    return None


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


def build(model, name, source, start, until, seconds, shape):
    """The new take's keys: {(node, path): values}, at `times`."""
    take = Take(model, source)
    calm = Take(model, CALM[0])
    until = take.duration if until is None else until
    seconds = (until - start) if seconds is None else seconds
    count = max(2, int(round(seconds * RATE)) + 1)
    times = np.linspace(0.0, seconds, count)
    sources = start + (until - start) * times / seconds
    shapes = [shape(t / seconds) for t in times]
    nodes = model.json["nodes"]
    channels = {}
    for (i, path) in take.channels:
        values = np.array([take.at(i, path, t) for t in sources])
        part = part_of(nodes[i].get("name", ""))
        if path == "rotation" and part not in (None, "fingers"):
            rest = calm.at(i, path, CALM[1])
            values = np.array([slerp(rest, q, keep[part]) for q, (keep, _) in zip(values, shapes)])
        elif path == "translation" and nodes[i].get("name") == "Hips":
            rest = calm.at(i, path, CALM[1])
            values = np.array([rest + (v - rest) * keep["hips"] for v, (keep, _) in zip(values, shapes)])
        channels[(i, path)] = values
    swing(model, calm, channels, [degrees for _, degrees in shapes])
    if source == "Land":
        on_the_ground(model, calm, channels, sources)
    return times, channels


def pose_at(model, calm, channels, key):
    """Every node's place in the file's space at one key of `channels`."""
    every = range(len(model.json["nodes"]))
    turns = {i: channels[(i, "rotation")][key] if (i, "rotation") in channels else calm.at(i, "rotation", 0.0)
             for i in every}
    places = {i: channels[(i, "translation")][key] if (i, "translation") in channels
              else calm.at(i, "translation", 0.0) for i in every}
    return world_places(model, turns, places)


def swing(model, calm, channels, degrees):
    """Turns each upper arm forward by `degrees` at each key, about the
    line across the body (in the world: so both arms swing the same way)."""
    for key, angle in enumerate(degrees):
        if abs(angle) < 1e-3:
            continue
        placed = pose_at(model, calm, channels, key)
        turn = about(ACROSS, -np.radians(angle))
        for name in SWUNG:
            i = model.names[name]
            above = placed[model.parent[i]][:3, :3]
            local = quat_matrix(channels[(i, "rotation")][key])
            channels[(i, "rotation")][key] = matrix_quat(above.T @ turn @ above @ local)


def on_the_ground(model, calm, channels, sources):
    """From the touch down, moves the hips so the lower foot stands where
    the Idle's do."""
    nodes = model.json["nodes"]
    every = range(len(nodes))
    feet = [model.names["LeftFoot"], model.names["RightFoot"]]
    hips = model.names["Hips"]
    calm_pose = world_places(model, {i: calm.at(i, "rotation", CALM[1]) for i in every},
                             {i: calm.at(i, "translation", CALM[1]) for i in every})
    ground = min(calm_pose[f][1, 3] for f in feet)
    for key, t in enumerate(sources):
        placed = pose_at(model, calm, channels, key)
        low = min(placed[f][1, 3] for f in feet)
        # Reaching for the ground, a foot is only kept out of it.
        if t < TOUCH_DOWN and low >= ground:
            continue
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        channels[(hips, "translation")][key] += above.T @ np.array([0.0, ground - low, 0.0])
        if t < TOUCH_DOWN:
            continue
        # The library lands on both feet: the other, lifted by the smaller
        # squat, is brought down to the ground too.
        placed = pose_at(model, calm, channels, key)
        for side in ("Left", "Right"):
            if placed[model.names[side + "Foot"]][1, 3] > ground + 0.002:
                reach_down(model, channels, placed, side, ground, key)


def between(a, b):
    """The least turn taking direction `a` to direction `b`."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    axis = np.cross(a, b)
    sine = np.linalg.norm(axis)
    if sine < 1e-9:
        return np.eye(3)
    return about(axis / sine, np.arctan2(sine, np.dot(a, b)))


def reach_down(model, channels, placed, side, ground, key):
    """Bends the leg on `side` (thigh and knee, the knee kept in its
    plane) so its ankle is at `ground`, the foot keeping its turn in the
    world, so the sole lands flat as the library's does."""
    thigh, shin, foot = (model.names[side + b] for b in ("UpperLeg", "LowerLeg", "Foot"))
    a, b, c = (placed[i][:3, 3] for i in (thigh, shin, foot))
    target = np.array([c[0], ground, c[2]])
    upper, lower = np.linalg.norm(b - a), np.linalg.norm(c - b)
    to = target - a
    reach = min(np.linalg.norm(to), upper + lower - 1e-4)
    way = to / np.linalg.norm(to)
    bent = (b - a) - np.dot(b - a, way) * way
    bent /= np.linalg.norm(bent)
    angle = np.arccos(np.clip((upper ** 2 + reach ** 2 - lower ** 2) / (2 * upper * reach), -1.0, 1.0))
    knee = a + upper * (np.cos(angle) * way + np.sin(angle) * bent)
    ankle = a + way * reach
    first = between(b - a, knee - a)
    second = between(first @ (c - b), ankle - knee)
    thigh_world = first @ placed[thigh][:3, :3]
    shin_world = second @ first @ placed[shin][:3, :3]
    hips_world = placed[model.parent[thigh]][:3, :3]
    channels[(thigh, "rotation")][key] = matrix_quat(hips_world.T @ thigh_world)
    channels[(shin, "rotation")][key] = matrix_quat(thigh_world.T @ shin_world)
    channels[(foot, "rotation")][key] = matrix_quat(shin_world.T @ placed[foot][:3, :3])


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
    for name, source, start, until, seconds, shape in TAKES:
        times, channels = build(model, name, source, start, until, seconds, shape)
        add(model, name, times, channels)
        print(f"jump_natural: {name} from {source}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
