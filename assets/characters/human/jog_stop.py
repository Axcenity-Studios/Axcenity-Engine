"""Adds stops from a jog to the starter takes: `JogStopLeft` and
`JogStopRight`, braking on the left foot and on the right.

The library has no stop: a character that let go of the keys at a jog
blended from mid-stride to the standing `Idle` in about a quarter second,
the feet sliding together and the body coming upright with no weight
going anywhere (2026-12-26, coordinator's review of movement stage 4b).
A person stopping from a jog plants the next foot ahead to brake, the
body sinking a little and the chest coming upright, even back, while it
glides on over that foot; the back foot swings up beside it, and the
weight rocks forward again and settles into the stance.

Each take starts where the library's jog (`Run`) puts its braking foot
down ahead (`PLANT`) and ends on the Idle's first pose (`CALM`), so it
runs on into the Idle. In between, at each key:

- Every part above the legs turns from the jog's pose to the Idle's
  (`settled`), and the chest pitches back of that as it brakes and
  forward again as the weight comes back (`LEAN`, about the line across
  the body). The head is kept a share level against it (`STEADY`), the
  arms swing forward and back with the brake (`SWING`), and the hips
  sink as the braking leg takes the weight and rise to standing (`SINK`).
- The legs reach for where each foot is (two bones, the knee kept in the
  plane it bends in): the braking foot stays on the ground and glides
  back under the body as the body stops (`GLIDE`); the other foot swings
  up from behind and comes down in the Idle's stance (`STEP`). Stopping
  on the right, whose foot stands behind in the Idle, the right foot
  glides only part of the way and then takes a short step back into the
  stance (`SETTLE`), as a person shuffles into a stance after stopping.

    python jog_stop.py            (no Blender needed)
    python jog_stop.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_jog_stop` on the armature) so a second run changes
nothing. Run it after `relaxed_stand.py`, whose Idle it ends on, then
copy the file into the sample projects as `animations.py` says (test
`the_jog_stops_brake_on_planted_feet_and_end_standing`,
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
from jump_natural import (  # noqa: E402
    ACROSS, Take, add, between, bump, part_of, pose_at, slerp, smoothstep,
)

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_jog_stop", 2
SOURCE = "Run"
CALM = ("Idle", 0.0)
RATE = 30.0
#: Where in the jog each foot comes down ahead, as a share of its length.
PLANT = {"Left": 0.0, "Right": 0.5}
#: Seconds each take lasts.
SECONDS = 1.0
#: How quickly the body slows once let go of, metres a second each
#: second: the Natural movement preset's `Deceleration` (36 units a
#: second each second, at 5 units to 1.75 m).
SLOWING = 36.0 * 1.75 / 5.0
#: How far the body glides on over each braking foot, metres: the first
#: step down takes the most, the second the rest (so a stop from a sprint,
#: which glides about a metre once its foot is down, brakes on both, and
#: one from a slower jog starts at the second).
GLIDES = (0.8, 0.35)
#: Where the second braking foot comes down ahead of the hips, metres,
#: on each side.
SECOND = {"Left": 0.35, "Right": 0.1}
#: Seconds the foot that braked first takes from lifting to coming down
#: in the stance, and its lift, metres.
STEP_UP = 0.22
LIFT = 0.05
#: A foot the stops leave this far or more from its place in the stance
#: (metres) steps into it at `SETTLE` (start and end seconds, lift).
SETTLE = (0.5, 0.72, 0.06)
SHUFFLE = 0.08
#: Seconds the parts above the legs take to turn to the Idle's pose.
SETTLED = 0.6
#: The chest's pitch away from that, degrees (forward positive) at a time
#: in seconds: back as it brakes, forward as the weight comes back.
LEAN = ((-23.0, 0.04, 0.2, 0.45), (2.0, 0.35, 0.5, 0.8))
#: How much of the chest's pitch the head takes back, to keep the eyes on
#: where they look.
STEADY = 0.6
#: Degrees the arms swing forward of the pose as the body brakes.
SWING = (8.0, 0.04, 0.18, 0.55)
#: How far the hips sink as the braking legs take the weight, metres.
SINK = (0.07, 0.0, 0.16, 0.55)
#: Seconds before the end over which the keys come to the Idle's pose
#: exactly.
CLOSE = (0.18, 0.02)
#: The trunk bones that pitch, with their share of the lean.
PITCHED = (("Spine", 0.35), ("Chest", 0.35), ("UpperChest", 0.3))
TAKES = {"Left": "JogStopLeft", "Right": "JogStopRight"}


def travelled(t):
    """How far the body has glided `t` seconds into a stop, metres:
    slowing evenly from the speed that carries it the two glides."""
    total = sum(GLIDES)
    speed = np.sqrt(2.0 * SLOWING * total)
    t = min(max(t, 0.0), speed / SLOWING)
    return min(speed * t - 0.5 * SLOWING * t * t, total)


def when_travelled(distance):
    """The seconds into a stop at which the body has glided `distance`."""
    total = sum(GLIDES)
    speed = np.sqrt(2.0 * SLOWING * total)
    return (speed - np.sqrt(max(speed * speed - 2.0 * SLOWING * distance, 0.0))) / SLOWING


def shaped(curve, t):
    """`curve` (size, starts, peaks, gone) at `t` seconds."""
    size, start, top, gone = curve
    return size * bump(t - start, top - start, gone - start)


def place_of(placed, model, name):
    return placed[model.names[name]][:3, 3].copy()


def turn_of(placed, model, name):
    return placed[model.names[name]][:3, :3].copy()


def reach(model, channels, placed, side, target, foot_world, key):
    """Bends the leg on `side` (thigh and knee, the knee kept in its
    plane) so its ankle is at `target`, the foot turned to `foot_world`."""
    thigh, shin, foot = (model.names[side + b] for b in ("UpperLeg", "LowerLeg", "Foot"))
    a, b, c = (placed[i][:3, 3] for i in (thigh, shin, foot))
    upper, lower = np.linalg.norm(b - a), np.linalg.norm(c - b)
    to = target - a
    reach_ = min(np.linalg.norm(to), upper + lower - 1e-4)
    way = to / np.linalg.norm(to)
    # The knee bends the way the body faces, a little out as the pose has it.
    pole = np.array([0.3 * (b - a)[0] / max(np.linalg.norm(b - a), 1e-6), 0.0, 1.0])
    bent = pole - np.dot(pole, way) * way
    bent /= np.linalg.norm(bent)
    angle = np.arccos(np.clip((upper ** 2 + reach_ ** 2 - lower ** 2) / (2 * upper * reach_), -1.0, 1.0))
    knee = a + upper * (np.cos(angle) * way + np.sin(angle) * bent)
    ankle = a + way * reach_
    first = between(b - a, knee - a)
    second = between(first @ (c - b), ankle - knee)
    thigh_world = first @ placed[thigh][:3, :3]
    shin_world = second @ first @ placed[shin][:3, :3]
    hips_world = placed[model.parent[thigh]][:3, :3]
    channels[(thigh, "rotation")][key] = matrix_quat(hips_world.T @ thigh_world)
    channels[(shin, "rotation")][key] = matrix_quat(thigh_world.T @ shin_world)
    channels[(foot, "rotation")][key] = matrix_quat(shin_world.T @ foot_world)


def turn_slerp(a, b, f):
    return quat_matrix(slerp(matrix_quat(a), matrix_quat(b), f))


def pitch(model, channels, calm, key, name, degrees):
    """Turns bone `name` forward by `degrees` about the line across the
    body, in the world, at `key`."""
    if abs(degrees) < 1e-4:
        return
    placed = pose_at(model, calm, channels, key)
    i = model.names[name]
    above = placed[model.parent[i]][:3, :3]
    local = quat_matrix(channels[(i, "rotation")][key])
    turn = about(ACROSS, np.radians(degrees))
    channels[(i, "rotation")][key] = matrix_quat(above.T @ turn @ above @ local)


def swung(start, end, u, lift):
    """A foot's place `u` (0 to 1) of the way through a step."""
    place = start + (end - start) * u
    place[1] += lift * np.sin(np.pi * u)
    return place


def build(model, side):
    """The take braking first on `side`: its keys, {(node, path): values},
    at `times`."""
    other = "Right" if side == "Left" else "Left"
    jog, calm = Take(model, SOURCE), Take(model, CALM[0])
    start = PLANT[side] * jog.duration
    times = np.linspace(0.0, SECONDS, int(round(SECONDS * RATE)) + 1)
    keyed = sorted(set(jog.channels) | {k for k in calm.channels if k[1] != "scale"})
    channels = {}
    # Everything turns and moves from the jog's planted pose to the Idle's.
    for (i, path) in keyed:
        if path == "scale":
            channels[(i, path)] = np.array([jog.at(i, path, start) for _ in times])
            continue
        a, b = jog.at(i, path, start), calm.at(i, path, CALM[1])
        shares = [smoothstep(0.0, SETTLED, t) for t in times]
        if path == "rotation":
            channels[(i, path)] = np.array([slerp(a, b, f) for f in shares])
        else:
            channels[(i, path)] = np.array([a + (b - a) * f for f in shares])
    first = {k: v[:1] for k, v in channels.items()}
    planted = pose_at(model, calm, first, 0)
    standing = pose_at(model, calm, {k: v[-1:] for k, v in channels.items()}, 0)
    # The second braking foot comes down as the jog's would on its side.
    landing = pose_at(model, calm, {k: np.array([jog.at(k[0], k[1], PLANT[other] * jog.duration)])
                                    for k in channels}, 0)
    foot = {s_: s_ + "Foot" for s_ in ("Left", "Right")}
    stance = {s_: place_of(standing, model, foot[s_]) for s_ in foot}
    ground = stance[side][1]
    hips = model.names["Hips"]
    # The first braking foot: down where the jog puts it, gliding on as
    # the body goes over it until the second comes down, then stepping up
    # into its place in the stance.
    down = place_of(planted, model, foot[side])
    second_at = when_travelled(GLIDES[0])
    second = place_of(landing, model, foot[other])
    second[1] = ground
    second[2] = SECOND[other]
    behind = place_of(planted, model, foot[other])
    turns = {
        side: (turn_of(planted, model, foot[side]), turn_of(standing, model, foot[side])),
        other: (turn_of(landing, model, foot[other]), turn_of(standing, model, foot[other])),
    }
    lifted = turn_of(planted, model, foot[other])

    def first_foot(t):
        if t <= second_at:
            place = down.copy()
            place[2] -= travelled(t)
            place[0] += (stance[side][0] - down[0]) * t / second_at
            place[1] = down[1] + (ground - down[1]) * smoothstep(0.0, 0.08, t)
            return place, turn_slerp(*turns[side], smoothstep(0.0, second_at, t) * 0.5)
        off = down.copy()
        off[2] -= travelled(second_at)
        off[0], off[1] = stance[side][0], ground
        u = smoothstep(second_at, second_at + STEP_UP, t)
        half = turn_slerp(*turns[side], 0.5)
        return swung(off, stance[side], u, LIFT), turn_slerp(half, turns[side][1], u)

    def second_foot(t):
        if t < second_at:
            # Swinging through from behind to come down ahead.
            u = smoothstep(0.0, second_at, t)
            return swung(behind, second, u, 0.0), turn_slerp(lifted, turns[other][0], u)
        place = second.copy()
        place[2] -= travelled(t) - travelled(second_at)
        place[0] += (stance[other][0] - second[0]) * smoothstep(second_at, SECONDS * 0.5, t)
        turn = turn_slerp(*turns[other], smoothstep(second_at, SECONDS * 0.5, t))
        left = place[2] - stance[other][2]
        if abs(left) >= SHUFFLE:
            # Too far from its place in the stance: a short step into it.
            u = smoothstep(SETTLE[0], SETTLE[1], t)
            place = swung(place, stance[other], u, SETTLE[2])
        return place, turn

    for key, t in enumerate(times):
        lean = shaped(LEAN[0], t) + shaped(LEAN[1], t)
        placed = pose_at(model, calm, channels, key)
        above = placed[model.parent[hips]][:3, :3]
        channels[(hips, "translation")][key] -= above.T @ np.array([0.0, shaped(SINK, t), 0.0])
        for name, share in PITCHED:
            pitch(model, channels, calm, key, name, lean * share)
        pitch(model, channels, calm, key, "Head", -lean * STEADY)
        for arm in ("LeftUpperArm", "RightUpperArm"):
            pitch(model, channels, calm, key, arm, -shaped(SWING, t))
        for which, path in ((side, first_foot), (other, second_foot)):
            placed = pose_at(model, calm, channels, key)
            reach(model, channels, placed, which, *path(t), key)
    # The last keys come to the Idle's pose exactly, so it runs on.
    for (i, path), values in channels.items():
        if path == "scale":
            continue
        end = calm.at(i, path, CALM[1])
        for key, t in enumerate(times):
            f = smoothstep(SECONDS - CLOSE[0], SECONDS - CLOSE[1], t)
            if path == "rotation":
                values[key] = slerp(values[key], end, f)
            else:
                values[key] = values[key] + (end - values[key]) * f
    return times, channels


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
        print(f"jog_stop: {ANIMATIONS} already has the stops from a jog")
        return
    if args.check:
        print(f"jog_stop: {ANIMATIONS} has no stops from a jog")
        sys.exit(1)
    if marked(model) or any(a["name"] in TAKES.values() for a in model.json["animations"]):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    for side, name in TAKES.items():
        times, channels = build(model, side)
        add(model, name, times, channels)
        print(f"jog_stop: {name}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
