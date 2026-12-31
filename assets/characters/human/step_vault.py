"""Adds stepping over at a walk to the starter takes: `StepVault`, played
while the character controller steps it over a box or a low wall at a walk
(`crates/character/src/vault.rs`, 2026-12-31).

Walked at, a box knee to chest high was mantled: the body rose straight
up in front of it with the hands short of the top, stood on it, walked
along it and fell off the far side (coordinator, 2026-12-31, from a film
beside a motion capture of a person stepping over a 0.99 m box). A person
walking at a box like that doesn't stop: about a metre out the leading
(left) foot lifts, the right hand goes down onto the top just past its
near edge, the left foot steps onto the top, the hips rise about half a
metre over it with the back folded forward over the hand, the right leg
swings through between the hand and the left foot, the left foot pushes
off, the right comes down beyond and the left swings over and down ahead,
walking on. The capture is a reference only (its rights are unclear):
these keys are our own, made from its timing and heights.

The take is keyed for a `NOMINAL` box at the walk's pace and in the
course's own frame: the controller moves the body along it (up until the
left foot is on the top, a little lower as the right swings over, down to
the ground beyond, `Vault::feet_at`), and plays the take by how far it has
got (`Vault::phase`), so the keys hold the body where it is in that box
whatever it steps over. At each key:

- Every part above the legs turns from the walk's pose where its right
  foot comes down (`TAKE_OFF`) to the one where its left comes down
  ahead (`LAND`), so the take walks on.
- The hips roll right side down, toward the hand and away from the left
  foot up on the top, and turn left as the right leg drives through, then
  right as the left swings over (`ROLL`, `YAW`); the back folds forward
  over the hand (`LEAN`, shared by the hips, spine and chest), the head
  kept a share level (`STEADY`).
- The right hand reaches for the top just past its near edge (`PLANT`)
  and is held there in the world while the body goes over, let go as the
  left foot leaves the top; the game puts it on the real top (`anim`
  `hands.rs`), the palm turned most of the way flat (`FLAT`). The left arm
  swings out and forward for balance (`BALANCE`).
- Each ankle goes where `FEET` has it over the ground along the course
  (the left onto the top and held there, the right through and down
  beyond), the knees toward `KNEES` (`vault.leg_reach`), and the elbows
  and knees fold on their hinges.

    python step_vault.py            (no Blender needed)
    python step_vault.py --check

It adds the take to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_step_vault` on the armature) so a second run changes
nothing. Run it after `brisk_walk.py`, whose walk it starts and ends on,
and `hinges.py`. Then copy the file into the sample projects as
`animations.py` says (test `stepping_over_puts_a_foot_on_the_top_and_swings_the_other_over`,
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
from jump_natural import Take, add, between, pose_at, slerp, smoothstep  # noqa: E402
from vault import axis_angle, curve, palm_down, place_of, turn_world, two_bone  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_step_vault", 1
NAME = "StepVault"
SOURCE = "BriskWalk"
CALM = "Idle"
RATE = 30.0
#: Where in the walk (a share of its length) the right foot comes down
#: and where the left does.
TAKE_OFF, LAND = 0.5, 0.0
#: The body's height and walking speed (metres, metres a second), and the
#: box the keys are made for: its height and depth.
HEIGHT, SPEED = 1.75, 1.75
NOMINAL = (0.9, 0.5)
#: The controller's course (`vault.rs`, shares of the body's height): how
#: far from the face it starts, how far ahead of its middle the left foot
#: goes onto the top and how far past the near edge, how far short of the
#: far face its middle is as that foot pushes off, how far past it as the
#: right comes down and as the left does; how far under the top it is at its highest, and how
#: far it sinks while the right leg swings over (at most half its rise).
REACH, FOOT, IN, BEFORE, PAST, AGAIN = 0.53, 0.27, 0.143, 0.083, 0.23, 0.41
UNDER, SAG = 0.2, 0.047
#: Where along the way (metres from where it starts) the face is, and the
#: course's times: the left foot on the top (a quarter of a metre past its
#: near edge), off it (the middle short of the far face), the right down
#: beyond, the left down ahead (the take's length).
FACE = REACH * HEIGHT
ON_AT = (FACE + min(NOMINAL[1] * 0.5, IN * HEIGHT) - FOOT * HEIGHT) / SPEED
OFF_AT = (FACE + NOMINAL[1] - BEFORE * HEIGHT) / SPEED
DOWN_AT = (FACE + NOMINAL[1] + PAST * HEIGHT) / SPEED
SECONDS = (FACE + NOMINAL[1] + AGAIN * HEIGHT) / SPEED
CREST = NOMINAL[0] - UNDER * HEIGHT
#: Degrees the hips roll right side down, turn left (from above) and the
#: back folds forward (hips and spine together), at times in seconds
#: (Catmull-Rom between). The capture's, about four fifths as far.
ROLL = ((0.0, 0.0), (0.1, 10.0), (0.25, 24.0), (0.33, 28.0), (0.45, 26.0), (0.6, 24.0),
        (0.72, 24.0), (0.85, 24.0), (0.95, 20.0), (1.05, 12.0), (1.15, 5.0), (SECONDS, 0.0))
YAW = ((0.0, 0.0), (0.12, 3.0), (0.25, 14.0), (0.33, 18.0), (0.45, 10.0), (0.6, 6.0),
       (0.75, -4.0), (0.85, -14.0), (0.97, -20.0), (1.1, -12.0), (SECONDS, 0.0))
LEAN = ((0.0, 0.0), (0.12, 12.0), (0.25, 40.0), (0.33, 62.0), (0.45, 78.0), (0.6, 76.0),
        (0.7, 62.0), (0.8, 34.0), (0.9, 8.0), (0.98, -6.0), (1.08, -4.0), (SECONDS, 0.0))
#: How much of the fold the hips take (the spine and chest the rest), how
#: much of the hips' turn the spine turns back, and how much of the fold
#: and roll the neck turns back.
HIPS_SHARE, UNWIND, STEADY = 0.5, 0.3, 0.5
#: The right hand: from the walk's swing toward the top (its place across
#: the way, metres right of the middle, and in from the near edge), held
#: there in the world from `PLANT_AT` until `LET_GO` (seconds), as the
#: left foot leaves the top (`hands.rs` lets go at 0.6 of a vault).
REACH_FROM, PLANT_AT, LET_GO, BACK_BY = 0.05, 0.26, 0.70, 0.92
PLANT = (-0.22, 0.12)
#: How high the wrist's joint is over the top with the palm on it, metres,
#: how much of the way to flat the palm turns, and how far over the top
#: the hand comes before it goes down onto it.
PALM, FLAT, OVER_EDGE = 0.065, 0.7, 0.12
#: The left arm out for balance: the hand's place from the left shoulder
#: (out, up, ahead, metres) at times, eased in and out.
BALANCE = ((0.0, (0.25, -0.45, 0.10)), (0.2, (0.32, -0.30, 0.40)), (0.6, (0.36, -0.28, 0.40)),
           (0.9, (0.32, -0.12, 0.34)), (SECONDS, (0.25, -0.45, 0.10)))
BALANCE_IN = (0.04, 0.22, 1.0, SECONDS)
#: Each ankle's place over the ground along the course (x left of the
#: way, y up, z along it from where the middle starts, metres) at times
#: in seconds; `None` keeps the walk's (where the take starts and ends).
FEET = {
    "Left": ((0.0, None), (0.12, (0.14, 0.46, 0.30)), (0.25, (0.16, 1.20, 0.86)),
             (ON_AT, (0.16, NOMINAL[0] + 0.105, 1.12)), (OFF_AT, (0.16, NOMINAL[0] + 0.105, 1.12)),
             (0.85, (0.34, 1.12, 1.30)), (0.95, (0.36, 0.98, 1.78)), (1.06, (0.24, 0.70, 2.10)),
             (1.15, (0.15, 0.30, 2.40)), (SECONDS, None)),
    "Right": ((0.0, None), (0.22, (-0.135, 0.10, 0.385)), (0.32, (-0.08, 0.35, 0.50)),
              (0.42, (-0.02, 0.92, 0.66)), (0.50, (0.0, 1.16, 0.95)), (0.58, (0.0, 1.18, 1.22)),
              (0.66, (-0.02, 1.13, 1.58)), (0.78, (-0.06, 0.66, 1.84)), (0.92, (-0.10, 0.17, 1.80)),
              (1.0, (-0.12, 0.086, 1.80)), (SECONDS, None)),
}
#: Which way each knee points (x left, y up, z ahead, of the turned hips).
KNEES = {
    "Left": ((0.0, (0.1, 0.3, 1.0)), (ON_AT, (0.15, 0.5, 1.0)), (SECONDS, (0.1, 0.3, 1.0))),
    "Right": ((0.0, (-0.1, 0.3, 1.0)), (0.5, (0.0, 0.6, 1.0)), (SECONDS, (-0.1, 0.3, 1.0))),
}


def box_bottom(t):
    """Where the controller has the body's box `t` seconds in, metres over
    the ground (`Vault::feet_at` for the `NOMINAL` box)."""
    sag = min(SAG * HEIGHT, CREST * 0.5)
    if t <= ON_AT:
        u = t / ON_AT
        return CREST * u * u * (3 - 2 * u)
    if t <= OFF_AT:
        u = (t - ON_AT) / (OFF_AT - ON_AT)
        return CREST - sag * u * u * (3 - 2 * u)
    u = min((t - OFF_AT) / (DOWN_AT - OFF_AT), 1.0)
    return (CREST - sag) * (1 - u * u)


def in_box(point, t, rest_hips):
    """A place over the ground along the course (x left, y up, z along) in
    the body's box `t` seconds in, from the hips' rest."""
    x, y, z = point
    return np.array([rest_hips[0] + x, y - box_bottom(t), rest_hips[2] + z - SPEED * t])


def out_of_box(point, t, rest_hips):
    """A place in the body's box `t` seconds in, over the ground along the
    course (`in_box` undone)."""
    x, y, z = point
    return np.array([x - rest_hips[0], y + box_bottom(t), z - rest_hips[2] + SPEED * t])


def build(model):
    """The take's keys, {(node, path): values}, at `times`."""
    walk, calm = Take(model, SOURCE), Take(model, CALM)
    times = np.linspace(0.0, SECONDS, int(round(SECONDS * RATE)) + 1)
    start, end = TAKE_OFF * walk.duration, LAND * walk.duration
    keyed = sorted(set(walk.channels) | {k for k in calm.channels if k[1] != "scale"})
    channels = {}
    shares = [smoothstep(0.0, SECONDS, t) for t in times]
    for (i, path) in keyed:
        a, b = walk.at(i, path, start), walk.at(i, path, end)
        if path == "rotation":
            channels[(i, path)] = np.array([slerp(a, b, f) for f in shares])
        else:
            channels[(i, path)] = np.array([a + (b - a) * f for f in shares])
    first = pose_at(model, calm, {k: v[:1] for k, v in channels.items()}, 0)
    last = pose_at(model, calm, {k: v[-1:] for k, v in channels.items()}, 0)
    walk_feet = {s: (place_of(first, model, s + "Foot"), place_of(last, model, s + "Foot")) for s in ("Left", "Right")}
    rest_pose = pose_at(model, calm, {k: np.array([calm.at(k[0], k[1], 0.0)]) for k in calm.channels}, 0)
    rest_hips = place_of(rest_pose, model, "Hips")
    import hinges
    legs = {limb.side: limb for limb in hinges.limbs_of(model) if limb.kind == "leg"}
    held = None
    up = np.array([0.0, 1.0, 0.0])
    for key, t in enumerate(times):
        # The body: rolled and turned, folded over the hand, the head kept
        # a share level.
        roll, yaw = np.radians(float(curve(ROLL, t))), np.radians(float(curve(YAW, t)))
        lean = np.radians(float(curve(LEAN, t)))
        facing = about(up, yaw)
        trunk = facing @ about(np.array([0.0, 0.0, 1.0]), roll) @ about(np.array([1.0, 0.0, 0.0]), lean * HIPS_SHARE)
        turn_world(model, channels, calm, key, "Hips", trunk)
        across = trunk @ np.array([1.0, 0.0, 0.0])
        unwind = about(up, -yaw * UNWIND / 3.0)
        bend = lean * (1.0 - HIPS_SHARE) * 0.5
        turn_world(model, channels, calm, key, "Spine", about(across, bend) @ unwind)
        turn_world(model, channels, calm, key, "Chest", about(across, bend) @ unwind)
        turn_world(model, channels, calm, key, "UpperChest", unwind)
        back = about(np.array([1.0, 0.0, 0.0]), -lean * STEADY) @ about(np.array([0.0, 0.0, 1.0]), -roll * STEADY)
        turn_world(model, channels, calm, key, "Neck", back)
        # The right hand: toward the top just past its near edge, held
        # there in the world, then back to the walk's swing.
        placed = pose_at(model, calm, channels, key)
        on_top = (PLANT[0], NOMINAL[0] + PALM, FACE + PLANT[1])
        if t >= PLANT_AT and held is None:
            held = on_top
        if held is not None and t <= LET_GO:
            target, f = in_box(held, t, rest_hips), 1.0
        else:
            above = OVER_EDGE * (1.0 - smoothstep(PLANT_AT - 0.06, PLANT_AT, t))
            target = in_box((on_top[0], on_top[1] + above, on_top[2]), min(t, PLANT_AT), rest_hips)
            if t > LET_GO:
                target = in_box(on_top, LET_GO, rest_hips)
            f = smoothstep(REACH_FROM, PLANT_AT, t) * (1.0 - smoothstep(LET_GO, BACK_BY, t))
        hand = place_of(placed, model, "RightHand")
        if f > 0:
            two_bone(model, channels, placed, ("RightUpperArm", "RightLowerArm", "RightHand"),
                     hand + (target - hand) * f, np.array([-0.6, -0.2, -1.0]), key)
            palm = palm_down(model, pose_at(model, calm, channels, key), "Right")
            flat = between(palm, np.array([0.0, -1.0, 0.0]))
            turn_world(model, channels, calm, key, "RightHand", about(*axis_angle(flat, f * FLAT)))
        # The left arm out and forward for balance.
        placed = pose_at(model, calm, channels, key)
        s0, s1, s2, s3 = BALANCE_IN
        g = smoothstep(s0, s1, t) * (1.0 - smoothstep(s2, s3, t))
        if g > 0:
            shoulder = place_of(placed, model, "LeftUpperArm")
            hand = place_of(placed, model, "LeftHand")
            out = facing @ curve(BALANCE, t)
            two_bone(model, channels, placed, ("LeftUpperArm", "LeftLowerArm", "LeftHand"),
                     hand + (shoulder + out - hand) * g, np.array([0.3, -0.3, -1.0]), key)
        # The legs.
        for side in ("Left", "Right"):
            placed = pose_at(model, calm, channels, key)
            # Where the ankle is over the ground along the course, between
            # the places keyed there (the walk's at the ends), and so where
            # it is in the box now.
            world = []
            for pt, p in FEET[side]:
                if p is None:
                    k = int(round(pt * RATE))
                    walk_ankle = walk_feet[side][0] + (walk_feet[side][1] - walk_feet[side][0]) * shares[k]
                    p = out_of_box(walk_ankle, pt, rest_hips)
                world.append((pt, np.asarray(p, float)))
            ankle = in_box(curve(world, t), t, rest_hips)
            hip, walk_knee = (place_of(placed, model, side + b) for b in ("UpperLeg", "LowerLeg"))
            knee = trunk @ curve(KNEES[side], t)
            # Standing on the top, the left foot is flat on it (the idle's
            # foot, turned the way the hips face).
            end_world = None
            if side == "Left":
                w = smoothstep(ON_AT - 0.1, ON_AT, t) * (1.0 - smoothstep(OFF_AT, OFF_AT + 0.1, t))
                if w > 0:
                    foot = model.names[side + "Foot"]
                    now = matrix_quat(placed[foot][:3, :3])
                    flat = matrix_quat(facing @ rest_pose[foot][:3, :3])
                    end_world = quat_matrix(slerp(now, flat, w))
            two_bone(model, channels, placed, (side + "UpperLeg", side + "LowerLeg", side + "Foot"),
                     ankle, knee, key, end_world=end_world, limb=legs[side], free=1.0)
    return times, channels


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
        print(f"step_vault: {ANIMATIONS} already has the step over")
        return
    if args.check:
        print(f"step_vault: {ANIMATIONS} has no step over")
        sys.exit(1)
    if marked(model) or any(a["name"] == NAME for a in model.json["animations"]):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import hinges
    if marked(model, hinges.MARK) < hinges.VERSION:
        raise ValueError(f"{path}: run hinges.py first, whose joints the legs keep to")
    if not any(a["name"] == SOURCE for a in model.json["animations"]):
        raise ValueError(f"{path}: run brisk_walk.py first, whose walk this starts and ends on")
    times, channels = build(model)
    add(model, NAME, times, channels)
    written = {"done": {}, "users": hinges.users(model)}
    report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
    print(hinges.summary(NAME, report))
    print(f"step_vault: {NAME}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
