"""Adds a boxer's three punches to the starter takes, thrown from and back
to `FightStance` (`fight_stance.py`): `BoxingJab` (lead hand),
`BoxingCross` (rear hand, straight) and `BoxingHook` (rear hand, bent arm),
the hand fighter's jab, cross and hook (`crates/gameplay/src/combat.rs`).

The library's punches don't land as a boxer's do (seen on the Hand Combat
sample's side-view strips, 2026-12-29): its jab keeps the elbow bent and
goes past the shoulder, and its hook is a lunge that drops the head to
the waist and swings the fist below the belt. A boxer's straight punch
turns the hip and shoulder of the punching side forward, the arm comes to
nearly straight at chin height with the fist turned over, the rear heel
comes up as the hip turns, and the hand comes straight back to the face.
A hook keeps the elbow bent near a right angle at shoulder height and
swings the fist across by turning the whole body, the rear heel turned up
and out; the other hand stays at the chin.

Version 2 (2026-12-29, Paul found the fighting stiff): measured, every
part of a punch started and peaked on the same frame and the fist held
at full reach. A real punch goes up the body one part after another: the
hips lead, the chest follows (and turns on a little past the blow, then
settles back), and the fist comes last, staying out through the blow's
window while the body turns on, then easing back.

Each take is made at `RATE` keys a second from curves (seconds, value):
how far the punching hand is out (`OUT`), the hips' and chest's turns about
the upright (`HIPS`, `CHEST`, degrees: positive turns the right side
forward), the hips' shift forward (`AHEAD`, metres), how far the rear heel
lifts and turns out (`HEEL`, `PIVOT`, degrees) and how far the other hand
comes to the chin (`COVER`). The head keeps facing ahead (`EYES` of the
turn undone at the neck). The feet stay where they stand, the rear one
rolling up on its ball.

    python punches.py            (no Blender needed)
    python punches.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_punches`) so a second run changes nothing. Run it after
`fight_stance.py`. Then copy the file into the sample projects as
`animations.py` says (test `the_boxing_punches_land_straight_and_come_back`,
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
from posture import about, matrix_quat, quat_matrix  # noqa: E402
from vault import curve, place_of, turn_world, two_bone  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_punches", 2
STANCE = "FightStance"
#: Whose fist the punches close to.
FIST = ("PunchJab", 0.0)
RATE = 60.0
#: Where the straight punches aim, from the feet (the body faces +Z): a
#: chin at the stance's height, an arm and a half ahead.
AIM = np.array([0.0, 1.43, 1.2])
#: How straight the arm comes: its joint's reach, of the whole arm.
STRAIGHT = 0.97
#: The hook's hand from its shoulder in the body's own frame, before the
#: turn (metres): out to the side and ahead, a little over the shoulder,
#: which bends the elbow about 110 degrees; and which way the elbow points,
#: out and up. The body's turn swings it across.
HOOK_HAND = np.array([-0.22, 0.10, 0.36])
HOOK_ELBOW = np.array([-1.0, 0.5, -0.2])
#: Where the other hand goes when it covers: from the head (the left's;
#: the right's mirrored), as `fight_stance.COVER`.
CHIN = np.array([0.075, -0.04, 0.17])
#: Share of the body's turn the neck undoes, so the eyes stay on the target.
EYES = 0.8

PUNCHES = {
    "BoxingJab": {
        "side": "Left",
        "length": 0.5,
        "OUT": ((0.0, 0.0), (0.04, 0.05), (0.11, 1.0), (0.15, 1.0), (0.2, 0.72), (0.3, 0.0), (0.5, 0.0)),
        "HIPS": ((0.0, 0.0), (0.07, -7.0), (0.13, -9.5), (0.18, -8.0), (0.34, 0.0), (0.5, 0.0)),
        "CHEST": ((0.0, 0.0), (0.025, -0.5), (0.1, -13.0), (0.145, -16.5), (0.19, -14.0), (0.36, 0.0), (0.5, 0.0)),
        "AHEAD": ((0.0, 0.0), (0.08, 0.025), (0.13, 0.035), (0.18, 0.03), (0.34, 0.0), (0.5, 0.0)),
        "HEEL": ((0.0, 0.0), (0.08, 10.0), (0.14, 13.0), (0.18, 12.0), (0.34, 0.0), (0.5, 0.0)),
        "PIVOT": ((0.0, 0.0), (0.5, 0.0)),
        "COVER": ((0.0, 0.0), (0.06, 1.0), (0.2, 1.0), (0.36, 0.0), (0.5, 0.0)),
    },
    "BoxingCross": {
        "side": "Right",
        "length": 0.6,
        "OUT": ((0.0, 0.0), (0.06, 0.05), (0.15, 1.0), (0.19, 1.0), (0.25, 0.7), (0.36, 0.0), (0.6, 0.0)),
        "HIPS": ((0.0, 0.0), (0.1, 27.0), (0.17, 35.0), (0.23, 32.0), (0.44, 0.0), (0.6, 0.0)),
        "CHEST": ((0.0, 0.0), (0.03, 1.0), (0.13, 21.0), (0.185, 28.0), (0.24, 24.5), (0.46, 0.0), (0.6, 0.0)),
        "AHEAD": ((0.0, 0.0), (0.11, 0.05), (0.17, 0.07), (0.23, 0.06), (0.44, 0.0), (0.6, 0.0)),
        "HEEL": ((0.0, 0.0), (0.11, 29.0), (0.18, 33.0), (0.24, 32.0), (0.44, 0.0), (0.6, 0.0)),
        "PIVOT": ((0.0, 0.0), (0.11, 23.0), (0.18, 26.0), (0.24, 25.0), (0.44, 0.0), (0.6, 0.0)),
        "COVER": ((0.0, 0.0), (0.1, 1.0), (0.3, 1.0), (0.45, 0.0), (0.6, 0.0)),
    },
    "BoxingHook": {
        "side": "Right",
        "length": 0.65,
        "hook": True,
        "OUT": ((0.0, 0.0), (0.1, 1.0), (0.3, 1.0), (0.48, 0.0), (0.65, 0.0)),
        "HIPS": ((0.0, 0.0), (0.08, -8.0), (0.18, 22.0), (0.25, 33.0), (0.31, 30.0), (0.5, 0.0), (0.65, 0.0)),
        "CHEST": ((0.0, 0.0), (0.1, -7.0), (0.21, 19.0), (0.28, 28.0), (0.33, 25.0), (0.52, 0.0), (0.65, 0.0)),
        "AHEAD": ((0.0, 0.0), (0.22, 0.03), (0.28, 0.03), (0.5, 0.0), (0.65, 0.0)),
        "HEEL": ((0.0, 0.0), (0.09, 0.0), (0.22, 30.0), (0.3, 30.0), (0.5, 0.0), (0.65, 0.0)),
        "PIVOT": ((0.0, 0.0), (0.09, 0.0), (0.22, 30.0), (0.3, 30.0), (0.5, 0.0), (0.65, 0.0)),
        "COVER": ((0.0, 0.0), (0.1, 1.0), (0.36, 1.0), (0.5, 0.0), (0.65, 0.0)),
    },
}
UP = np.array([0.0, 1.0, 0.0])


def at(points, t):
    return float(curve(points, t))


def yaw(degrees):
    return about(UP, np.radians(degrees))


def other(side):
    return "Right" if side == "Left" else "Left"


def build(model, spec):
    """One punch's keys, {(node, path): values}, at `times`."""
    stance = Take(model, STANCE)
    fist = Take(model, FIST[0])
    times = np.linspace(0.0, spec["length"], int(round(spec["length"] * RATE)) + 1)
    keyed = sorted(k for k in stance.channels if k[1] != "scale")
    channels = {k: np.array([stance.at(*k, 0.0)] * len(times)) for k in keyed}
    names = model.names
    hips = names["Hips"]
    side, guard = spec["side"], other(spec["side"])
    sign = 1.0 if side == "Left" else -1.0
    first = pose_at(model, stance, channels, 0)
    feet = {name: (place_of(first, model, name + "Foot"), first[names[name + "Foot"]][:3, :3].copy(),
                   place_of(first, model, name + "Toes"), first[names[name + "Toes"]][:3, :3].copy())
            for name in ("Left", "Right")}
    loose = {k: v[0].copy() for k, v in channels.items() if k[1] == "rotation"}
    for key, t in enumerate(times):
        out = at(spec["OUT"], t)
        # The hands close as the punch goes out, and open to the stance's
        # loose fist as it comes back.
        closed = min(1.0, 2.0 * max(out, at(spec["COVER"], t)))
        for finger in finger_bones(model):
            if (finger, "rotation") in channels:
                channels[(finger, "rotation")][key] = slerp(loose[(finger, "rotation")],
                                                           fist.at(finger, "rotation", FIST[1]), closed)
        placed = pose_at(model, stance, channels, key)
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        channels[(hips, "translation")][key] = channels[(hips, "translation")][key] + above.T @ (
            np.array([0.0, -0.3, 1.0]) * at(spec["AHEAD"], t))
        hip_turn, chest_turn = at(spec["HIPS"], t), at(spec["CHEST"], t)
        turn_world(model, channels, stance, key, "Hips", yaw(hip_turn))
        for bone in ("Spine", "Chest", "UpperChest"):
            turn_world(model, channels, stance, key, bone, yaw(chest_turn / 3.0))
        turn_world(model, channels, stance, key, "Neck", yaw(-EYES * (hip_turn + chest_turn)))
        placed = pose_at(model, stance, channels, key)
        # The punching arm.
        shoulder = place_of(placed, model, side + "UpperArm")
        carried = place_of(placed, model, side + "Hand")
        upper = np.linalg.norm(place_of(placed, model, side + "LowerArm") - shoulder)
        lower = np.linalg.norm(carried - place_of(placed, model, side + "LowerArm"))
        if spec.get("hook"):
            body = yaw(hip_turn + chest_turn)
            thrown = shoulder + body @ HOOK_HAND
            pole = body @ HOOK_ELBOW
        else:
            way = AIM - shoulder
            way /= np.linalg.norm(way)
            thrown = shoulder + STRAIGHT * (upper + lower) * way
            pole = np.array([0.35 * sign, -1.0, -0.2])
        target = carried + (thrown - carried) * out
        # The elbow turns from where the stance has it to where the punch
        # wants it as the hand goes out, so it doesn't snap.
        was = place_of(placed, model, side + "LowerArm") - 0.5 * (shoulder + carried)
        pole = (1.0 - out) * was / np.linalg.norm(was) + out * pole / np.linalg.norm(pole)
        if out > 1e-4:
            two_bone(model, channels, placed, (side + "UpperArm", side + "LowerArm", side + "Hand"), target, pole, key)
            placed = pose_at(model, stance, channels, key)
            # The fist turned over, knuckles up, as the punch lands.
            hand = place_of(placed, model, side + "MiddleProximal") - place_of(placed, model, side + "Hand")
            back = knuckles_up(model, placed, side)
            if back is not None:
                turn_world(model, channels, stance, key, side + "Hand", np.eye(3) if out < 0.5 else
                           partial(back, min(1.0, 2.0 * (out - 0.5))))
                placed = pose_at(model, stance, channels, key)
        # The other hand at the chin.
        cover = at(spec["COVER"], t)
        if cover > 1e-4:
            head = place_of(placed, model, "Head")
            mirror = np.array([-sign, 1.0, 1.0])
            spot = head + yaw(hip_turn + chest_turn) @ (CHIN * mirror)
            held = place_of(placed, model, guard + "Hand")
            two_bone(model, channels, placed, (guard + "UpperArm", guard + "LowerArm", guard + "Hand"),
                     held + (spot - held) * cover, np.array([0.25 * -sign, -1.0, 0.1]), key)
            placed = pose_at(model, stance, channels, key)
        # The feet stay put; the rear one rolls up on its ball.
        for name in ("Left", "Right"):
            ankle, foot_world, ball, toes_world = feet[name]
            rear = name == "Right"
            lift = at(spec["HEEL"], t) if rear else 0.0
            pivot = at(spec["PIVOT"], t) if rear else 0.0
            ahead = ball - ankle
            ahead[1] = 0.0
            ahead /= np.linalg.norm(ahead)
            across = np.cross(UP, ahead)
            # Whichever way about `across` lifts the heel.
            up = max((about(across, s * np.radians(lift)) for s in (1.0, -1.0)),
                     key=lambda turn: (turn @ (ankle - ball))[1])
            roll = yaw(pivot) @ up
            new_ankle = ball + roll @ (ankle - ball)
            knee = place_of(placed, model, name + "LowerLeg") - place_of(placed, model, name + "UpperLeg")
            two_bone(model, channels, placed, (name + "UpperLeg", name + "LowerLeg", name + "Foot"), new_ankle,
                     knee / np.linalg.norm(knee), key, end_world=roll @ foot_world)
            placed = pose_at(model, stance, channels, key)
            # The toes stay flat on the floor.
            toes = names[name + "Toes"]
            if (toes, "rotation") in channels:
                foot_now = placed[names[name + "Foot"]][:3, :3]
                channels[(toes, "rotation")][key] = matrix_quat(foot_now.T @ yaw(pivot) @ toes_world)
            placed = pose_at(model, stance, channels, key)
    return times, channels


def knuckles_up(model, placed, side):
    """The world turn that brings the back of `side`'s hand to face up."""
    at_ = lambda name: place_of(placed, model, side + name)
    fingers = at_("MiddleProximal") - at_("Hand")
    across = at_("IndexProximal") - at_("LittleProximal")
    back = np.cross(fingers, across) if side == "Right" else np.cross(across, fingers)
    back /= np.linalg.norm(back)
    along = fingers / np.linalg.norm(fingers)
    want = UP - np.dot(UP, along) * along
    if np.linalg.norm(want) < 1e-6:
        return None
    want /= np.linalg.norm(want)
    return turn_between(back, want)


def partial(turn, share):
    angle = np.arccos(np.clip((np.trace(turn) - 1.0) / 2.0, -1.0, 1.0))
    if angle < 1e-6:
        return np.eye(3)
    axis = np.array([turn[2, 1] - turn[1, 2], turn[0, 2] - turn[2, 0], turn[1, 0] - turn[0, 1]])
    return about(axis / np.linalg.norm(axis), angle * share)


def turn_between(a, b):
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    axis = np.cross(a, b)
    s = np.linalg.norm(axis)
    if s < 1e-9:
        return np.eye(3)
    return about(axis / s, np.arctan2(s, np.dot(a, b)))


FINGERS = ("Thumb", "Index", "Middle", "Ring", "Little")
JOINTS = ("Proximal", "Intermediate", "Distal")


def finger_bones(model):
    return [model.names[s + f + j] for s in ("Left", "Right") for f in FINGERS for j in JOINTS
            if s + f + j in model.names]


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
        print(f"punches: {ANIMATIONS} already has the boxing punches")
        return
    if args.check:
        print(f"punches: {ANIMATIONS} has no boxing punches")
        sys.exit(1)
    names = {a["name"] for a in model.json["animations"]}
    if marked(model) or names & set(PUNCHES):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import fight_stance
    import hinges
    if marked(model, fight_stance.MARK) < fight_stance.VERSION:
        raise ValueError(f"{path}: run fight_stance.py first")
    written = {"done": {}, "users": hinges.users(model)}
    for name, spec in PUNCHES.items():
        times, channels = build(model, spec)
        add(model, name, times, channels)
        report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
        print(hinges.summary(name, report))
        print(f"punches: {name}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
