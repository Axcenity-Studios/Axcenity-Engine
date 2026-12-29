"""Adds a roll out of a high landing to the starter takes: `LandRoll`,
played while the character controller rolls on at a run after landing
from higher than `HardLandingHeight` with `LandingRoll` on
(`crates/character/src/landing.rs`).

The library's `Roll` is a dive roll from standing: it springs up and
forward, legs straight, for half a second before it goes over onto the
ground, and it ends standing still 1.5 s in. A person landing from high
up at a run takes the fall in the legs and goes straight on over into
the roll, coming up running. `LandRoll` is the library's landing (`Land`)
for its first `SQUAT` seconds, the knees folding as the feet meet the
ground, turning over `MIX` into the library's roll from where it goes
over onto the ground, hands first (`FROM`), to where it is up on its feet (`TO`),
played `SPEED` times as fast so it is up about when the controller's
roll ends (`landing.rs` `ROLL_TIME`), and turning over its last `JOIN`
seconds to the jog's pose where the left foot comes down ahead (`Run`,
`LAND`), so it runs on into the jog. Going over, the dive's straight
legs are drawn up toward the chest (`TUCK`), the chin tucked and the
body leaned over its right shoulder (`OVER`), so the hands, the right
shoulder and upper back, the hips and then the feet take the floor and
the head carries no weight; the hips are lifted wherever a joint would
go lower than the body is thick there (`THICK`, `HEAD_UP`) and lowered
while it lies on its back (`ON_BACK`, `BACK`) so it touches the floor.

    python land_roll.py            (no Blender needed)
    python land_roll.py --check

It adds the take to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_land_roll` on the armature) so a second run changes
nothing. Run it after `hinges.py` and `vault.py`: it bends its own take's
elbows and knees on their hinges as `hinges.py` did the others'
(`hinges.settle_take`). Then copy the file into the sample projects as
`animations.py` says (test `the_landing_roll_goes_down_and_comes_up_running`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from jump_natural import Take, add, part_of, pose_at, slerp, smoothstep  # noqa: E402
from posture import about, matrix_quat, quat_matrix  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_land_roll", 1
NAME = "LandRoll"
#: The library's landing from a fall, whose first `SQUAT` seconds take the
#: fall in the legs, and its roll, from where it goes over onto the
#: ground (`FROM`) to where it is up on its feet again (`TO`).
LAND_TAKE, SQUAT = "Land", 0.12
#: Where in the landing it starts: on its first pose the knees are a few
#: degrees past straight.
LAND_FROM = 0.03
SOURCE = "Roll"
FROM, TO = 0.42, 1.15
#: Seconds over which the squat turns into the roll, and how much later
#: the legs follow (they push off once the hands go down).
MIX = 0.22
LEGS_LATE = 0.05
#: The joints kept off the floor, and the head's top, `CROWN` metres up
#: the head from its joint, kept `CROWN_ROOM` up.
KEPT_UP = ("Hips", "Spine", "Chest", "UpperChest", "Neck", "Head", "LeftShoulder", "RightShoulder",
           "LeftUpperArm", "RightUpperArm",
           "LeftLowerArm", "RightLowerArm", "LeftHand", "RightHand", "LeftLowerLeg", "RightLowerLeg",
           "LeftFoot", "RightFoot", "LeftToes", "RightToes")
CROWN, CROWN_ROOM = 0.2, 0.04
#: How far over the floor a joint is with the body there lying on it, in
#: metres: a joint need be no higher (the source takes' lowest is kept where
#: it is lower; the head's top is `CROWN_ROOM`).
THICK = {"LeftLowerLeg": 0.06, "RightLowerLeg": 0.06, "LeftFoot": 0.06, "RightFoot": 0.06,
         "LeftLowerArm": 0.045, "RightLowerArm": 0.045, "LeftHand": 0.03, "RightHand": 0.03,
         "LeftShoulder": 0.07, "RightShoulder": 0.07, "LeftUpperArm": 0.08, "RightUpperArm": 0.08}
#: The head carries no weight: it is kept this far up (its joint, the back
#: of the head, its top).
HEAD_UP = {"Neck": 0.09, "Head": 0.115, "Crown": 0.06}
#: The library's roll is a dive: going over, its legs reach straight up.
#: From `TUCK[0]` to `TUCK[1]` seconds into the take the thighs are drawn
#: up toward the chest by as much as `TUCK_DEGREES`, curling it into a ball.
TUCK = (0.17, 0.45)
TUCK_DEGREES = 30.0
#: Going over, the chin is tucked (`CHIN_DEGREES`, `NECK_SHARE` of it on
#: the neck, the rest on the head) and the body leaned over its right shoulder
#: (`LEAN_DEGREES`, about the way it rolls), so the upper back and the
#: shoulder take the floor, not the head, between `OVER`'s times.
OVER = (0.1, 0.5)
CHIN_DEGREES = 50.0
NECK_SHARE = 0.9
LEAN_DEGREES = 45.0
#: While it lies on its back, between `ON_BACK`'s times (eased in and out
#: over `ON_BACK_EASE`), it is lowered until the part nearest the floor
#: touches it: the back (`BACK` metres from its joints), the hips, a
#: shoulder.
ON_BACK = (0.24, 0.6)
ON_BACK_EASE = 0.05
BACK = {"Hips": 0.06, "Spine": 0.085, "Chest": 0.085, "UpperChest": 0.085}
#: How much faster than the library's the roll plays.
SPEED = 1.3
#: The jog it runs on into, and where in it (a share of its length): the
#: left foot coming down ahead.
JOG, LAND = "Run", 0.0
#: Seconds at the end over which it turns to the jog's pose.
JOIN = 0.2
#: Keys a second: it goes over fast, so twice the usual.
RATE = 60.0


def build(model):
    """The take's keys, {(node, path): values}, at `times`."""
    land, roll, jog = Take(model, LAND_TAKE), Take(model, SOURCE), Take(model, JOG)
    seconds = SQUAT + MIX / 2 + (TO - FROM) / SPEED
    times = np.linspace(0.0, seconds, int(round(seconds * RATE)) + 1)
    keyed = sorted(k for k in set(land.channels) | set(roll.channels) | set(jog.channels) if k[1] != "scale")
    nodes = model.json["nodes"]
    channels = {}
    for (node, path) in keyed:
        late = LEGS_LATE if part_of(nodes[node].get("name", "")) == "legs" else 0.0
        ends = jog.at(node, path, LAND * jog.duration)
        values = []
        for t in times:
            squat = land.at(node, path, LAND_FROM + min(t, SQUAT + MIX + late))
            over = roll.at(node, path, FROM + max(t - SQUAT - MIX / 2, 0.0) * SPEED)
            here = mix(squat, over, smoothstep(SQUAT + late, SQUAT + MIX + late, t), path)
            values.append(mix(here, ends, smoothstep(seconds - JOIN, seconds, t), path))
        channels[(node, path)] = np.array(values)
    tuck(model, channels, times)
    chin_and_shoulder(model, channels, times)
    floors = lowest(model, [(land, LAND_FROM, LAND_FROM + SQUAT), (roll, FROM, TO), (jog, 0.0, jog.duration)])
    # No joint need stay higher than the body is thick there.
    floors = {name: min(y, THICK.get(name, y)) for name, y in floors.items()}
    # The library's roll brings the head's top to the floor: a little room.
    floors["Crown"] = max(floors["Crown"], CROWN_ROOM)
    off_the_floor(model, channels, floors, times)
    return times, channels


def tuck(model, channels, times):
    """Draws the thighs up toward the chest between `TUCK`'s times, most in
    the middle."""
    calm = Take(model, JOG)
    hips, chest = model.names["Hips"], model.names["UpperChest"]
    middle, half = (TUCK[0] + TUCK[1]) / 2, (TUCK[1] - TUCK[0]) / 2
    for key, t in enumerate(times):
        share = 1.0 - smoothstep(0.0, 1.0, abs(t - middle) / half)
        if share <= 0.0:
            continue
        for side in ("Left", "Right"):
            thigh, knee = model.names[side + "UpperLeg"], model.names[side + "LowerLeg"]
            placed = pose_at(model, calm, channels, key)
            across = placed[hips][:3, 0] / np.linalg.norm(placed[hips][:3, 0])
            above = placed[model.parent[thigh]][:3, :3]
            local = quat_matrix(channels[(thigh, "rotation")][key])
            best = None
            for sign in (1.0, -1.0):
                turn = about(across, sign * np.radians(TUCK_DEGREES * share))
                turned = matrix_quat(above.T @ turn @ above @ local)
                trial = dict(channels)
                trial[(thigh, "rotation")] = channels[(thigh, "rotation")].copy()
                trial[(thigh, "rotation")][key] = turned
                to_chest = np.linalg.norm(pose_at(model, calm, trial, key)[knee][:3, 3] - placed[chest][:3, 3])
                if best is None or to_chest < best[0]:
                    best = (to_chest, turned)
            channels[(thigh, "rotation")][key] = best[1]


def turned_about(model, channels, key, bone, axis, degrees):
    """`bone`'s turn at `key` with a turn by `degrees` about `axis` (in the
    file's space) put before it."""
    calm = Take(model, JOG)
    placed = pose_at(model, calm, channels, key)
    above = placed[model.parent[bone]][:3, :3]
    local = quat_matrix(channels[(bone, "rotation")][key])
    return matrix_quat(above.T @ about(axis, np.radians(degrees)) @ above @ local)


def chin_and_shoulder(model, channels, times):
    """Tucks the chin and leans the body over its right shoulder between
    `OVER`'s times, most in the middle."""
    calm = Take(model, JOG)
    names = model.names
    middle, half = (OVER[0] + OVER[1]) / 2, (OVER[1] - OVER[0]) / 2
    for key, t in enumerate(times):
        share = 1.0 - smoothstep(0.0, 1.0, abs(t - middle) / half)
        if share <= 0.0:
            continue
        # The chin toward the chest: the head's top turns toward the front.
        for name, part in (("Neck", NECK_SHARE), ("Head", 1.0 - NECK_SHARE)):
            bone = names[name]
            placed = pose_at(model, calm, channels, key)
            across = placed[bone][:3, 0]
            front = placed[names["UpperChest"]][:3, 2]
            options = [turned_about(model, channels, key, bone, across, sign * CHIN_DEGREES * part * share)
                       for sign in (1.0, -1.0)]
            def up_toward_front(q):
                trial = dict(channels)
                trial[(bone, "rotation")] = channels[(bone, "rotation")].copy()
                trial[(bone, "rotation")][key] = q
                return pose_at(model, calm, trial, key)[names["Head"]][:3, 1] @ front
            channels[(bone, "rotation")][key] = max(options, key=up_toward_front)
        # Over the right shoulder: the whole body turned about the way it
        # rolls, the right shoulder lower.
        hips = names["Hips"]
        options = [turned_about(model, channels, key, hips, np.array([0.0, 0.0, 1.0]), sign * LEAN_DEGREES * share)
                   for sign in (1.0, -1.0)]
        def right_low(q):
            trial = dict(channels)
            trial[(hips, "rotation")] = channels[(hips, "rotation")].copy()
            trial[(hips, "rotation")][key] = q
            placed = pose_at(model, calm, trial, key)
            return placed[names["LeftUpperArm"]][1, 3] - placed[names["RightUpperArm"]][1, 3]
        channels[(hips, "rotation")][key] = max(options, key=right_low)


def mix(a, b, f, path):
    return slerp(a, b, f) if path == "rotation" else a + (b - a) * f


def heights(model, placed):
    """Each kept-up joint's height, and the head's top."""
    out = {name: placed[model.names[name]][1, 3] for name in KEPT_UP}
    head = placed[model.names["Head"]]
    out["Crown"] = head[1, 3] + CROWN * head[1, 1]
    return out


def lowest(model, spans):
    """How low each kept-up joint goes in the source takes' spans."""
    floors = {}
    for take, start, until in spans:
        channels = {key: np.array([take.at(*key, t) for t in np.arange(start, until + 1e-6, 1 / RATE)])
                    for key in take.channels}
        for key in range(len(next(iter(channels.values())))):
            for name, y in heights(model, pose_at(model, take, channels, key)).items():
                floors[name] = min(floors.get(name, np.inf), y)
    return floors


def off_the_floor(model, channels, floors, times):
    """Lifts the hips at each key by as much as the joint furthest below its
    floor (`floors`, by name) is; on its back (`ON_BACK`), also lowers them
    until the nearest touches it."""
    hips = model.names["Hips"]
    calm = Take(model, JOG)
    floors = dict(floors, **BACK, **HEAD_UP)
    for key, t in enumerate(times):
        placed = pose_at(model, calm, channels, key)
        low = heights(model, placed)
        gap = min(y - floors[name] for name, y in low.items())
        down = smoothstep(ON_BACK[0] - ON_BACK_EASE, ON_BACK[0], t) * (1.0 - smoothstep(ON_BACK[1], ON_BACK[1] + ON_BACK_EASE, t))
        move = -gap if gap < 0.0 else -gap * down
        if move != 0.0:
            above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
            channels[(hips, "translation")][key] += above.T @ np.array([0.0, move, 0.0])


def marked(model, mark=MARK):
    return max((node.get("extras") or {}).get(mark, 0) for node in model.json["nodes"])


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
        print(f"land_roll: {ANIMATIONS} already has the landing roll")
        return
    if args.check:
        print(f"land_roll: {ANIMATIONS} has no landing roll")
        sys.exit(1)
    if marked(model) or any(a["name"] == NAME for a in model.json["animations"]):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import hinges
    if marked(model, hinges.MARK) < hinges.VERSION:
        raise ValueError(f"{path}: run hinges.py first")
    times, channels = build(model)
    add(model, NAME, times, channels)
    written = {"done": {}, "users": hinges.users(model)}
    report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
    print(hinges.summary(NAME, report))
    print(f"land_roll: {NAME}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
