"""Adds the hand fighter's shoulder charge and the fall it knocks a body
into: `ShoulderCharge`, thrown from `FightStance` (`fight_stance.py`), and
`KnockedDown`, from the stance to lying on the back as `GetUp` starts
(`crates/gameplay/src/combat_system.rs`).

The library's had neither (seen on the Hand Combat sample's side-view
strips, 2026-12-29): the charge was the shield bash, an arm swing, and a
knocked-down body played `Knockback`, which starts crouched and kicks the
feet a metre up as it goes over backwards, so the body looked thrown.

- `ShoulderCharge`: the body drops a little and turns the lead (left)
  shoulder at the other (`TURN`), leaning in (`LEAN`) as the lead foot
  steps in (`STEP`) and the rear heel comes up; the lead arm folds across
  the chest under the shoulder (`TUCK`, from the head), the rear hand
  stays at the chin, and the head tips to the rear side, out of the way
  (`HEAD_TILT`), the eyes kept on the other (`EYES`). Then it comes back to the stance.
- `KnockedDown`: the head and chest snap back (`RECOIL`) and at once the
  body crosses into the library's own collapse (`Death`, from `FALL[0]` to
  `FALL[1]` seconds: knees and hips already folded, it sits back over its
  feet and goes down on its back, the hands reaching back for the floor,
  the feet on the floor until the back lands), then settles into
  `GetUp`'s first pose. Nothing in it leaves the floor by more than the
  legs' fall. Version 1 played `Death` from 0.35 s, its knees buckling
  forward first, so the body stood a moment before it fell (side-view
  strips, 2026-12-29). Version 3 (2026-12-29): the chin tucks as the back
  goes down (`NECK`), so the head lands after the shoulders, and it lies
  for `LIE` seconds rather than stopping dead straight: the head resting
  back on the floor, the right knee up (`KNEE`), the left arm out on the
  floor (`ARM_OUT`) and the chest breathing (`BREATH`), the head lifting
  as it ends. Version 4: the knee and the arm stay as they lie, and the
  Fighter fades `GetUp` in over the settled pose.
- `BoxingGetUp`: the library's `GetUp` with the hands brought in to the
  chest as the body comes up (`GATHER`): the left off the floor, the right
  off its knee, the elbows down, the fingers half closed as in the
  stance. The Fighter's stance takes over two thirds of the way up, and
  from there the guard is a short way up to the chin. Over `GetUp` the
  hands went from the floor and the knee straight to the chin and both
  forearms pointed ahead a moment, as a sleepwalker's (version 5,
  2026-12-29).

    python body_blows.py            (no Blender needed)
    python body_blows.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_body_blows`) so a second run changes nothing. Run it
after `punches.py`, then copy the file into the sample projects as
`animations.py` says (test `the_charge_and_knockdown_stay_on_the_floor`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from jump_natural import Take, add, pose_at, slerp  # noqa: E402
from posture import about, matrix_quat  # noqa: E402
from vault import curve, place_of, turn_world, two_bone  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_body_blows", 5
STANCE = "FightStance"
FIST = ("PunchJab", 0.0)
RATE = 60.0
UP, ACROSS = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0])

# The charge, over `CHARGE` seconds, from curves (seconds, value).
CHARGE = 0.75
#: Degrees the body turns its lead shoulder at the other (hips, chest).
TURN = (((0.0, 0.0), (0.12, -20.0), (0.3, -30.0), (0.4, -30.0), (0.68, 0.0), (CHARGE, 0.0)),
        ((0.0, 0.0), (0.12, -25.0), (0.3, -32.0), (0.4, -32.0), (0.68, 0.0), (CHARGE, 0.0)))
#: Degrees the chest leans in.
LEAN = ((0.0, 0.0), (0.12, 8.0), (0.3, 14.0), (0.4, 14.0), (0.68, 0.0), (CHARGE, 0.0))
#: Metres the hips drop and drive ahead.
DROP = ((0.0, 0.0), (0.12, 0.07), (0.3, 0.06), (0.4, 0.05), (0.68, 0.0), (CHARGE, 0.0))
DRIVE = ((0.0, 0.0), (0.12, 0.02), (0.3, 0.2), (0.4, 0.2), (0.68, 0.0), (CHARGE, 0.0))
#: Metres the lead foot steps in, and how high it lifts on the way.
STEP = ((0.0, 0.0), (0.14, 0.0), (0.28, 0.22), (0.45, 0.22), (0.68, 0.0), (CHARGE, 0.0))
LIFT = 0.05
#: Degrees the rear heel comes up.
HEEL = ((0.0, 0.0), (0.14, 5.0), (0.3, 28.0), (0.42, 28.0), (0.68, 0.0), (CHARGE, 0.0))
#: Where the lead hand folds to, from the head before the turn (metres):
#: across in front of the chest, the forearm under the shoulder.
TUCK = np.array([-0.08, -0.22, 0.2])
FOLD = ((0.0, 0.0), (0.12, 1.0), (0.45, 1.0), (0.66, 0.0), (CHARGE, 0.0))
#: Share of the body's turn the neck undoes, so the eyes stay on the
#: other, and degrees the head tips to the rear side, out of the way.
EYES = 0.6
#: Share of the lean the neck takes back, so the head stays up.
HEAD_UP = 0.8
HEAD_TILT = ((0.0, 0.0), (0.12, 14.0), (0.42, 18.0), (0.66, 0.0), (CHARGE, 0.0))
CHIN = np.array([-0.075, -0.04, 0.17])

# The fall, then lying until `GetUp` (the Fighter starts it 1.8 s after
# the blow).
DOWN = 0.95
LIE = 1.75
#: The library's collapse, seconds of `Death` played from `FALL_FROM`
#: while this one goes from `INTO[0]` to `INTO[1]`.
FALL = (0.6, 1.0)
INTO = (0.02, 0.45)
#: How far into the collapse, from the recoil (seconds), and then into
#: `GetUp`'s first pose.
CROSS = (0.0, 0.16)
SETTLE = (0.5, 0.68)
#: Degrees the chest and neck snap back, over the first moments.
RECOIL = ((0.0, 0.0), (0.05, 1.0), (0.1, 1.0), (0.3, 0.0), (DOWN, 0.0))
RECOIL_CHEST, RECOIL_NECK = 14.0, 24.0
#: Degrees the neck bends forward (the chin tucked as the back goes down,
#: so the head lands after the shoulders), then back (the head resting on
#: the floor), then lifting again as it gathers to get up.
NECK = ((0.0, 0.0), (0.3, 0.0), (0.45, 24.0), (0.64, 24.0), (0.85, -28.0), (1.45, -28.0), (1.7, 0.0), (LIE, 0.0))
#: Lying: degrees the right thigh comes up (the knee bending twice that,
#: the foot sliding in on the floor) and the left arm goes out on the
#: floor, kept to the end: the Fighter fades `GetUp` in over it
#: (version 3 laid them flat again first).
KNEE = ((0.0, 0.0), (0.75, 0.0), (1.05, 28.0), (LIE, 28.0))
ARM_OUT = ((0.0, 0.0), (0.7, 0.0), (0.95, 30.0), (LIE, 30.0))
#: Breathing on the floor: degrees the chest lifts, each breath's seconds,
#: from when, and how it comes and goes.
BREATH, BREATH_SECONDS, BREATH_FROM = 3.0, 0.8, 0.8
BREATHING = ((0.0, 0.0), (0.8, 0.0), (1.0, 1.0), (1.55, 1.0), (LIE, 0.0))
#: Getting up (`BoxingGetUp`): how far each hand is taken from `GetUp`'s
#: to its spot at the chest (the stance's guard, carried on the upper
#: chest, drawn in to `GATHER_IN` of the way and lowered by `GATHER_DROP` metres), from the moment it leaves the
#: floor or the knee, and back to `GetUp`'s at its end (for a body that
#: gets up into no stance).
GATHER = {"Left": ((0.0, 0.0), (1.0, 0.0), (1.16, 1.0), (1.36, 1.0), (1.53, 0.0)),
        "Right": ((0.0, 0.0), (0.88, 0.0), (1.06, 1.0), (1.36, 1.0), (1.53, 0.0))}
GATHER_IN, GATHER_DROP = 0.8, 0.08
#: Each joint's skin under it (metres): nothing goes under the floor.
SKIN = {"LeftFoot": 0.04, "RightFoot": 0.04, "LeftToes": 0.01, "RightToes": 0.01, "Hips": 0.08,
        "Head": 0.12, "UpperChest": 0.08, "LeftHand": 0.02, "RightHand": 0.02}


def at(points, t):
    return float(curve(points, t))


def smooth(u):
    u = min(max(u, 0.0), 1.0)
    return u * u * (3.0 - 2.0 * u)


def finger_bones(model, sides=("Left", "Right")):
    return [model.names[s + f + j] for s in sides for f in ("Thumb", "Index", "Middle", "Ring", "Little")
            for j in ("Proximal", "Intermediate", "Distal") if s + f + j in model.names]


def keyed(model, takes):
    return sorted({k for take in takes for k in take.channels if k[1] != "scale"})


def floor(model, take, channels, key):
    """Lifts the hips so no joint's skin is under the floor."""
    placed = pose_at(model, take, channels, key)
    low = min(place_of(placed, model, name)[1] - skin for name, skin in SKIN.items())
    if low < 0.0:
        hips = model.names["Hips"]
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        channels[(hips, "translation")][key] = channels[(hips, "translation")][key] + above.T @ (UP * -low)


def charge(model):
    stance, fist = Take(model, STANCE), Take(model, FIST[0])
    times = np.linspace(0.0, CHARGE, int(round(CHARGE * RATE)) + 1)
    channels = {k: np.array([stance.at(*k, 0.0)] * len(times)) for k in keyed(model, [stance])}
    names = model.names
    hips = names["Hips"]
    first = pose_at(model, stance, channels, 0)
    feet = {n: (place_of(first, model, n + "Foot"), first[names[n + "Foot"]][:3, :3].copy(),
                place_of(first, model, n + "Toes")) for n in ("Left", "Right")}
    for key, t in enumerate(times):
        for finger in finger_bones(model):
            if (finger, "rotation") in channels:
                channels[(finger, "rotation")][key] = slerp(channels[(finger, "rotation")][key],
                                                           fist.at(finger, "rotation", 0.0), at(FOLD, t))
        placed = pose_at(model, stance, channels, key)
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        channels[(hips, "translation")][key] += above.T @ np.array([0.0, -at(DROP, t), at(DRIVE, t)])
        hip_turn, chest_turn = at(TURN[0], t), at(TURN[1], t)
        turn_world(model, channels, stance, key, "Hips", about(UP, np.radians(hip_turn)))
        for bone in ("Spine", "Chest", "UpperChest"):
            turn_world(model, channels, stance, key, bone, about(UP, np.radians(chest_turn / 3.0)))
        body = about(UP, np.radians(hip_turn + chest_turn))
        for bone in ("Spine", "Chest"):
            turn_world(model, channels, stance, key, bone, about(body @ ACROSS, np.radians(at(LEAN, t) / 2.0)))
        placed = pose_at(model, stance, channels, key)
        # The eyes kept on the other, the head up and tipped to the rear
        # side: the shoulder leads, not the head.
        turn_world(model, channels, stance, key, "Neck",
                   about(np.array([0.0, 0.0, 1.0]), np.radians(at(HEAD_TILT, t)))
                   @ about(body @ ACROSS, np.radians(-HEAD_UP * at(LEAN, t)))
                   @ about(UP, np.radians(-EYES * (hip_turn + chest_turn))))
        placed = pose_at(model, stance, channels, key)
        head = place_of(placed, model, "Head")
        fold = at(FOLD, t)
        for side, spot, pole in (("Left", TUCK, np.array([1.0, -0.2, 0.6])),
                                 ("Right", CHIN, np.array([-0.25, -1.0, 0.1]))):
            if fold < 1e-4:
                continue
            held = place_of(placed, model, side + "Hand")
            target = head + body @ spot
            two_bone(model, channels, placed, (side + "UpperArm", side + "LowerArm", side + "Hand"),
                     held + (target - held) * fold, body @ pole, key)
            placed = pose_at(model, stance, channels, key)
        for name in ("Left", "Right"):
            ankle, foot_world, ball = feet[name]
            if name == "Left":
                step = at(STEP, t)
                lift = LIFT * np.sin(np.pi * min(max((t - 0.14) / 0.14, 0.0), 1.0))
                new_ankle, turn = ankle + np.array([0.0, lift, step]), np.eye(3)
            else:
                ahead_foot = ball - ankle
                ahead_foot[1] = 0.0
                ahead_foot /= np.linalg.norm(ahead_foot)
                across = np.cross(UP, ahead_foot)
                lift = np.radians(at(HEEL, t))
                turn = max((about(across, s * lift) for s in (1.0, -1.0)), key=lambda r: (r @ (ankle - ball))[1])
                new_ankle = ball + turn @ (ankle - ball)
            knee = place_of(placed, model, name + "LowerLeg") - place_of(placed, model, name + "UpperLeg")
            two_bone(model, channels, placed, (name + "UpperLeg", name + "LowerLeg", name + "Foot"), new_ankle,
                     knee / np.linalg.norm(knee), key, end_world=turn @ foot_world)
            placed = pose_at(model, stance, channels, key)
    return times, channels


def knocked_down(model):
    stance, fall, lying = Take(model, STANCE), Take(model, "Death"), Take(model, "GetUp")
    times = np.linspace(0.0, LIE, int(round(LIE * RATE)) + 1)
    keys = keyed(model, [stance, fall, lying])
    channels = {k: np.array([stance.at(*k, 0.0)] * len(times)) for k in keys}
    for key, t in enumerate(times):
        u = (t - INTO[0]) / (INTO[1] - INTO[0])
        d = FALL[0] + (FALL[1] - FALL[0]) * min(max(u, 0.0), 1.0)
        into, out = smooth((t - CROSS[0]) / (CROSS[1] - CROSS[0])), smooth((t - SETTLE[0]) / (SETTLE[1] - SETTLE[0]))
        for k in keys:
            a, b, c = stance.at(*k, 0.0), fall.at(*k, d), lying.at(*k, 0.0)
            if k[1] == "rotation":
                v = slerp(slerp(a, b, into), c, out)
            else:
                v = (a * (1 - into) + b * into) * (1 - out) + c * out
            channels[k][key] = v
        r = at(RECOIL, t)
        if r > 1e-4:
            turn_world(model, channels, stance, key, "Chest", about(ACROSS, np.radians(-RECOIL_CHEST * r)))
            turn_world(model, channels, stance, key, "Neck", about(ACROSS, np.radians(-RECOIL_NECK * r)))
        # Lying on its back along +Z (the feet that way): turning about
        # +X by a negative angle lifts what points at the feet.
        k = at(KNEE, t)
        if k > 1e-4:
            turn_world(model, channels, stance, key, "RightUpperLeg", about(ACROSS, np.radians(-k)))
            turn_world(model, channels, stance, key, "RightLowerLeg", about(ACROSS, np.radians(2.0 * k)))
        a = at(ARM_OUT, t)
        if a > 1e-4:
            # About up, the arm along the side swings out to the left (+X).
            turn_world(model, channels, stance, key, "LeftUpperArm", about(UP, np.radians(a)))
        b = at(BREATHING, t) * 0.5 * (1.0 - np.cos(2.0 * np.pi * max(t - BREATH_FROM, 0.0) / BREATH_SECONDS))
        if b > 1e-4:
            turn_world(model, channels, stance, key, "UpperChest", about(ACROSS, np.radians(-BREATH * b)))
        n = at(NECK, t)
        if abs(n) > 1e-4:
            turn_world(model, channels, stance, key, "Neck", about(ACROSS, np.radians(n)))
        floor(model, stance, channels, key)
    return times, channels


def boxing_get_up(model):
    stance, rise = Take(model, STANCE), Take(model, "GetUp")
    times = np.linspace(0.0, rise.duration, int(round(rise.duration * RATE)) + 1)
    keys = keyed(model, [rise, stance])
    channels = {k: np.array([rise.at(*k, t) for t in times]) for k in keys}
    names = model.names
    chest = names["UpperChest"]
    # The guard's hands, elbows and turns on the upper chest.
    guard = pose_at(model, stance, {k: np.array([stance.at(*k, 0.0)]) for k in keys}, 0)
    frame = guard[chest][:3, :3]
    held = {}
    for side in ("Left", "Right"):
        hand, elbow = place_of(guard, model, side + "Hand"), place_of(guard, model, side + "LowerArm")
        shoulder = place_of(guard, model, side + "UpperArm")
        middle = (shoulder + hand) / 2.0
        held[side] = (GATHER_IN * frame.T @ (hand - place_of(guard, model, "UpperChest")) - frame.T @ UP * GATHER_DROP,
                      frame.T @ (elbow - middle), frame.T @ guard[names[side + "Hand"]][:3, :3])
    for key, t in enumerate(times):
        for side in ("Left", "Right"):
            w = smooth(at(GATHER[side], t))
            if w < 1e-4:
                continue
            placed = pose_at(model, rise, channels, key)
            now = placed[chest][:3, :3]
            spot, pole, turn = held[side]
            hand = place_of(placed, model, side + "Hand")
            target = hand + (place_of(placed, model, "UpperChest") + now @ spot - hand) * w
            two_bone(model, channels, placed, (side + "UpperArm", side + "LowerArm", side + "Hand"), target,
                     now @ pole, key)
            k = (names[side + "Hand"], "rotation")
            if k in channels:
                lower = pose_at(model, rise, channels, key)[names[side + "LowerArm"]][:3, :3]
                channels[k][key] = slerp(channels[k][key], matrix_quat(lower.T @ (now @ turn)), w)
            for finger in finger_bones(model, side):
                if (finger, "rotation") in channels:
                    channels[(finger, "rotation")][key] = slerp(channels[(finger, "rotation")][key],
                                                               stance.at(finger, "rotation", 0.0), w)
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
        print(f"body_blows: {ANIMATIONS} already has the charge and the fall")
        return
    if args.check:
        print(f"body_blows: {ANIMATIONS} has no charge or fall")
        sys.exit(1)
    if marked(model) or {a["name"] for a in model.json["animations"]} & {"ShoulderCharge", "KnockedDown", "BoxingGetUp"}:
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import hinges
    import punches
    if marked(model, punches.MARK) < punches.VERSION:
        raise ValueError(f"{path}: run punches.py first")
    written = {"done": {}, "users": hinges.users(model)}
    for name, build in (("ShoulderCharge", charge), ("KnockedDown", knocked_down),
                        ("BoxingGetUp", boxing_get_up)):
        times, channels = build(model)
        add(model, name, times, channels)
        report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
        print(hinges.summary(name, report))
        print(f"body_blows: {name}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
